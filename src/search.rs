//! Search: words (FTS5 with BM25) and, as a fallback, meaning (centered vectors).

use crate::embed::Model;
use crate::memory::{NOW, Scope, COLUMNS, Memory, Kind, from_row, scope_index_hint, sees_all};
use crate::vectors;
use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};
use serde::Serialize;

/// Candidates requested from each list before filtering by tags and fusing.
const CANDIDATES: usize = 40;
/// The k of Reciprocal Rank Fusion (the one from the original paper).
const RRF_K: f64 = 60.0;
/// BM25 weights per column: title, content, tags, paths.
const BM25_WEIGHTS: &str = "3.0, 1.0, 2.0, 1.5";
const PINNED_BOOST: f64 = 1.5;
const RECENCY_BOOST: f64 = 0.3;
const RECENCY_DAYS: f64 = 90.0;

#[derive(Clone, Debug)]
pub struct SearchOptions {
    pub scope: Scope,
    pub kind: Option<Kind>,
    /// If any, the memory has to carry all of them.
    pub tags: Vec<String>,
    pub limit: usize,
}

#[derive(Clone, Debug, Serialize)]
pub struct SearchResult {
    #[serde(flatten)]
    pub memory: Memory,
    pub score: f64,
    /// Cosine with the query, if it came up by meaning.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub similarity: Option<f32>,
    /// How many distinct query words the memory has (0 if it only came up by meaning).
    pub matched_words: usize,
    /// Why it scored what it did; only with `search_explained` (`--explain`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub explain: Option<Explain>,
}

/// The score of a result taken apart: what each lane gave it and what was applied afterwards.
/// `base` times every factor in `adjustments` is the final `score` (except in a reserved slot).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Explain {
    /// How the lanes were combined: "gemma" (EmbeddingGemma's cosine plus the words' weight),
    /// "reserve" or "fallback" (words first, meaning behind), "rrf" or "blend" (calibration only).
    pub fusion: &'static str,
    /// The words lane (FTS5 with BM25), if the memory has any query word.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub words: Option<WordsLane>,
    /// The meaning lane, if a model gave it a similarity.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meaning: Option<MeaningLane>,
    /// The score of both lanes together, before the adjustments.
    pub base: f64,
    /// The factors applied after fusing; none when it got in through a reserved slot.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub adjustments: Option<Adjustments>,
    /// It got in through the slot kept for what only the meaning lane sees as very similar
    /// (`Fusion::Reserve`): placed by its similarity, not by its score.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub reserved_slot: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct WordsLane {
    /// Position among the candidates by words (1 is the best).
    pub rank: usize,
    /// BM25 (title ×3, content, tags ×2, paths ×1.5), higher is better.
    pub bm25: f64,
    /// Share of the query words it has, each weighing its IDF (0 to 1).
    pub coverage: f64,
    /// How many distinct query words it has.
    pub matched_words: usize,
    /// What this lane added to `base`.
    pub contribution: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct MeaningLane {
    /// "embeddinggemma" or "static" (the small model of `vectors`).
    pub model: &'static str,
    /// Cosine with the query.
    pub similarity: f32,
    /// The minimum it needs to get in when no query word is in it.
    pub floor: f32,
    /// What this lane added to `base`.
    pub contribution: f64,
}

/// The factors `base` is multiplied by; 1 means it didn't apply.
#[derive(Clone, Debug, Serialize)]
pub struct Adjustments {
    pub pinned: f64,
    /// Based only on `inferred` evidence and not verified by a person.
    pub inferred: f64,
    /// Contradicted and waiting for the person to decide (`verdicts`).
    pub on_hold: f64,
    /// Its validity dates (`validity`) say it doesn't hold today.
    pub not_now: f64,
    /// 1 + 0.3 × 1 / (1 + age / 90 days).
    pub recency: f64,
    /// Days since it last changed.
    pub age_days: f64,
}

impl Explain {
    fn new(fusion: Fusion) -> Self {
        let fusion = match fusion {
            Fusion::Rrf { .. } => "rrf",
            Fusion::Fallback => "fallback",
            Fusion::Reserve { .. } => "reserve",
            Fusion::Blend { .. } => "blend",
        };
        Explain { fusion, ..Default::default() }
    }

    fn words(rank: usize, relevance: f64, matched_words: usize, contribution: f64) -> Option<WordsLane> {
        // `bm25` holds the whole relevance until `split_words` takes the coverage out of it.
        Some(WordsLane { rank, bm25: relevance, coverage: 0.0, matched_words, contribution })
    }
}

/// The numbers behind a search: what it returns, what it looked at and what it left out, so the
/// agent knows whether something stayed behind (`returned + dropped_by_limit + dropped_by_threshold
/// + dropped_by_other_day == candidates_seen`). Counting them costs nothing: the search already has every candidate in hand.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct SearchCounts {
    /// Rough tokens of what is handed back (`estimate_tokens` of the text the caller prints or sends).
    /// 0 until the caller fills it in with `with_tokens`: the search doesn't know how it will be shown.
    pub tokens: usize,
    /// Distinct memories that were candidates: every one that matched the query by words (the best
    /// `CANDIDATES`, or `limit` if it is higher), those meaning brought in, and the near misses by
    /// meaning. Kind and tags filter before: what they leave out was never a candidate.
    pub candidates_seen: usize,
    /// How many are returned.
    pub returned: usize,
    /// Relevant enough, but the limit was full: a higher `limit` would show them.
    pub dropped_by_limit: usize,
    /// Brought only by meaning, and below the minimum similarity by less than `NEAR_MISS`. Farther
    /// ones don't count: the vector index always returns its nearest neighbours, related or not.
    pub dropped_by_threshold: usize,
    /// Only with `as_of`: relevant, but its validity dates (`validity`) say it didn't hold that day.
    #[serde(default)]
    pub dropped_by_other_day: usize,
}

impl SearchCounts {
    /// The same counts with the tokens of `text`, what is actually handed back.
    pub fn with_tokens(self, text: &str) -> SearchCounts {
        SearchCounts { tokens: estimate_tokens(text), ..self }
    }

    /// How many stayed out, for whatever reason.
    pub fn dropped(&self) -> usize {
        self.dropped_by_limit + self.dropped_by_threshold + self.dropped_by_other_day
    }

    /// One line for the agent: «Search: 10 returned (~1240 tokens) of 23 candidates; left out: 12
    /// over the limit (a higher `limit` shows them), 1 just below the similarity threshold.»
    pub fn line(&self) -> String {
        let mut s = format!("Search: {} returned (~{} tokens) of {} candidates", self.returned, self.tokens, self.candidates_seen);
        let mut out = Vec::new();
        if self.dropped_by_limit > 0 {
            out.push(format!("{} over the limit (a higher `limit` shows them)", self.dropped_by_limit));
        }
        if self.dropped_by_threshold > 0 {
            out.push(format!("{} just below the similarity threshold", self.dropped_by_threshold));
        }
        if self.dropped_by_other_day > 0 {
            out.push(format!("{} that didn't hold that day", self.dropped_by_other_day));
        }
        if out.is_empty() {
            s.push_str("; nothing left out.");
        } else {
            s.push_str(&format!("; left out: {}.", out.join(", ")));
        }
        s
    }
}

/// A rough token count: one per 4 characters, rounded up. The usual rule of thumb for BPE
/// tokenizers on English and Spanish text; good to within ~25 %, which is enough to tell 200 tokens
/// from 4,000. No tokenizer is loaded: it has to cost nothing on every prompt.
pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

/// How far below the minimum similarity a memory that only meaning brings still counts as
/// left out by the threshold (see `SearchCounts::dropped_by_threshold`).
pub const NEAR_MISS: f32 = 0.1;

/// Words almost every text contains that don't help find anything (Spanish, English, Catalan).
/// Already without accents, as the index compares them.
const STOPWORDS: &[&str] = &[
    "a", "al", "algo", "como", "con", "de", "del", "el", "ella", "en", "es", "esa", "ese", "eso", "esta", "este", "esto",
    "la", "las", "le", "les", "lo", "los", "mas", "me", "mi", "muy", "no", "o", "para", "pero", "por", "que", "se",
    "si", "sin", "su", "sus", "te", "tu", "un", "una", "uno", "y", "ya", "an", "and", "are", "as", "at", "be", "but",
    "by", "for", "from", "has", "have", "how", "i", "if", "in", "is", "it", "its", "of", "on", "or", "that", "the",
    "this", "to", "was", "what", "when", "why", "with", "amb", "els", "per", "dels", "aixo", "pel",
];

pub(crate) fn strip_accents(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            c => c,
        })
        .collect()
}

/// Turns what a person types into a safe FTS5 query: each word in quotes
/// (no FTS5 syntax that could break the query), joined with OR so BM25 ranks by
/// how many match. From 3 letters on it goes twice, exact and as a prefix: «memoria» finds
/// «memorias», but the memory that says «memoria» adds both and comes first (otherwise, searching
/// «v20» could bring «v200» first). `None` if no word is left.
pub fn fts_query(text: &str) -> Option<String> {
    let terms = terms(text);
    let mut q: Vec<String> = terms
        .iter()
        .map(|p| match stem(p) {
            Some(r) => format!("\"{p}\" OR \"{r}\"*"),
            None if p.chars().count() >= 3 => format!("\"{p}\" OR \"{p}\"*"),
            None => format!("\"{p}\""),
        })
        .collect();
    q.dedup();
    (!q.is_empty()).then(|| q.join(" OR "))
}

/// Stem to also search other forms of the word («reinicia» → «reinici»: «reinicios»,
/// «reiniciar»): without the last two letters, in words of at least `STEM_MIN_LEN`. Spanish inflects
/// almost always at the end, and the prefix alone doesn't cover «reinicia» ↔ «reinicios».
pub(crate) fn stem(p: &str) -> Option<String> {
    stem_from(p, std::env::var("OMOIKANE_CALIBRAR_RAIZ").ok().and_then(|v| v.parse().ok()).unwrap_or(STEM_MIN_LEN))
}

/// `stem` with words of at least `min_len` letters (0, never). The calibration can't go under 3: a
/// shorter word would leave an empty stem (it would match everything), or none at all.
fn stem_from(p: &str, min_len: usize) -> Option<String> {
    let min_len = match min_len {
        0 => return None,
        n => n.max(3),
    };
    let n = p.chars().count();
    (n >= min_len && p.chars().all(char::is_alphabetic)).then(|| p.chars().take(n.saturating_sub(2)).collect())
}

/// The query words that count, lowercase.
pub fn terms(text: &str) -> Vec<String> {
    let words: Vec<String> =
        text.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).map(|p| p.to_lowercase()).collect();
    let useful: Vec<&String> = words.iter().filter(|p| !STOPWORDS.contains(&strip_accents(p).as_str())).collect();
    // If they were all stopwords («para qué es esto»), better search for them than search nothing.
    let chosen: Vec<&String> = if useful.is_empty() { words.iter().collect() } else { useful };
    chosen.into_iter().cloned().collect()
}

/// How many of the terms appear in the memory, with the same rule as the index: without accents and
/// by prefix from 3 letters on.
fn match_count(terms: &[String], m: &Memory) -> usize {
    let text = strip_accents(&format!("{} {} {}", m.title, m.content, m.tags.join(" ")).to_lowercase());
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let is_in = |t: &String| {
        let t = strip_accents(t);
        let t = stem(&t).unwrap_or(t);
        if t.chars().count() >= 3 { words.iter().any(|p| p.starts_with(&t)) } else { words.contains(&t.as_str()) }
    };
    let mut seen: Vec<String> = terms.iter().map(|t| strip_accents(t)).collect();
    seen.sort();
    seen.dedup();
    seen.iter().filter(|t| is_in(t)).count()
}

/// Like `coverage`, but each term weighs its IDF in the scope (Lucene, like the recall): a generic
/// word («golpe», «largo») doesn't lift the long note that contains everything.
fn idf_coverage(terms: &[String], m: &Memory, idf: &std::collections::HashMap<String, f64>) -> f64 {
    let text = strip_accents(&format!("{} {} {}", m.title, m.content, m.tags.join(" ")).to_lowercase());
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|p| !p.is_empty()).collect();
    let mut seen: Vec<String> = terms.iter().map(|t| strip_accents(t)).collect();
    seen.sort();
    seen.dedup();
    let total: f64 = seen.iter().map(|t| idf.get(t).copied().unwrap_or(0.0)).sum();
    if total <= 0.0 {
        return 0.0;
    }
    let inside: f64 = seen
        .iter()
        .filter(|t| {
            let r = stem(t).unwrap_or_else(|| t.to_string());
            if r.chars().count() >= 3 { words.iter().any(|p| p.starts_with(r.as_str())) } else { words.contains(&r.as_str()) }
        })
        .map(|t| idf.get(t).copied().unwrap_or(0.0))
        .sum();
    inside / total
}

/// Lucene IDF of each term (without accents) in the scope, counting through the index like the search.
fn term_idf(db: &Connection, terms: &[String], o: &SearchOptions) -> Result<std::collections::HashMap<String, f64>> {
    let n: f64 = crate::memory::count(db, &o.scope)? as f64;
    let mut q = if sees_all(db, &o.scope) {
        db.prepare("SELECT count(*) FROM memory_fts WHERE memory_fts MATCH ?1")?
    } else {
        db.prepare(&format!(
            "SELECT count(*) FROM memory_fts JOIN memory m {} ON m.n = memory_fts.rowid
             WHERE memory_fts MATCH ?1 AND {}",
            scope_index_hint(db),
            o.scope.sql()
        ))?
    };
    let mut v = std::collections::HashMap::new();
    for t in terms {
        let t = strip_accents(t);
        if v.contains_key(&t) {
            continue;
        }
        let query = match stem(&t) {
            Some(r) => format!("\"{r}\"*"),
            None if t.chars().count() >= 3 => format!("\"{t}\"*"),
            None => format!("\"{t}\""),
        };
        let df = q.query_row(params![query], |f| f.get::<_, i64>(0)).unwrap_or(0) as f64;
        let d = df.max(1.0);
        v.insert(t, (1.0 + (n - d + 0.5) / (d + 0.5)).ln());
    }
    Ok(v)
}

/// What fraction of the terms appears in the memory (0 to 1). Breaks ties when BM25 can't tell, which
/// is normal with few memories (if a word is in half of them, its IDF is zero).
fn coverage(terms: &[String], m: &Memory) -> f64 {
    let mut distinct: Vec<String> = terms.iter().map(|t| strip_accents(t)).collect();
    distinct.sort();
    distinct.dedup();
    if distinct.is_empty() {
        return 0.0;
    }
    match_count(terms, m) as f64 / distinct.len() as f64
}

/// Search: the order by words (BM25) rules; the vector adds behind what is very similar and
/// the words didn't find. Then pinned and recency weigh in. Without a model, only words.
pub fn search(db: &mut Connection, text: &str, o: &SearchOptions, model: Option<&Model>) -> Result<Vec<SearchResult>> {
    Ok(search_counted(db, text, o, model)?.0)
}

/// `search`, with its numbers (`SearchCounts`; the tokens are left for the caller).
pub fn search_counted(db: &mut Connection, text: &str, o: &SearchOptions, model: Option<&Model>) -> Result<(Vec<SearchResult>, SearchCounts)> {
    search_base(db, text, o, model, vectors::SEARCH_SIMILARITY, FUSION, true, true, false)
}

/// `search`, with each result's score taken apart (`SearchResult::explain`): the same results in
/// the same order, recorded as recalled the same way.
pub fn search_explained(db: &mut Connection, text: &str, o: &SearchOptions, model: Option<&Model>) -> Result<Vec<SearchResult>> {
    Ok(search_explained_counted(db, text, o, model)?.0)
}

/// `search_explained`, with its numbers, as `search_counted`.
pub fn search_explained_counted(db: &mut Connection, text: &str, o: &SearchOptions, model: Option<&Model>) -> Result<(Vec<SearchResult>, SearchCounts)> {
    search_base(db, text, o, model, vectors::SEARCH_SIMILARITY, FUSION, true, true, true)
}

/// How the list by words and the list by meaning are combined.
#[derive(Clone, Copy, Debug)]
pub enum Fusion {
    /// RRF: each list contributes `weight / (k + rank)`; the vector with the given weight (the words, 1).
    Rrf { vector_weight: f64 },
    /// The order by words rules; the vector only adds, behind, what the words didn't find.
    Fallback,
    /// Like the fallback, but the last `slots` places are reserved for what only the
    /// vector finds with at least `min_similarity`: with the plain fallback, words almost always
    /// fill the limit and a paraphrase that only the vector sees never got in. It doesn't change the
    /// first places.
    Reserve { slots: usize, min_similarity: f32 },
    /// Score by words (BM25 + coverage, divided by the best's) plus `weight` per
    /// similarity point above `min_similarity`: the vector reorders, but only when it is really
    /// similar. What only the vector brings gets in if it passes the minimum similarity, as in the fallback.
    Blend { weight: f64, min_similarity: f32 },
}

/// Fallback and not RRF: with 127 real notes, RRF dropped the first hit from 98 % (words only)
/// to 84 % (weight 1) or 90 % (weight 0.5); the fallback keeps it at 98 %. With one slot reserved at the
/// end for what the vector sees as very similar (from 0.4), one more paraphrase out of 70 gets into the top 5,
/// without changing anything else in 310 blind questions.
const FUSION: Fusion = Fusion::Reserve { slots: 1, min_similarity: 0.4 };

/// From how many letters the stem is also searched (see `stem`); 0, never.
const STEM_MIN_LEN: usize = 6;

/// Only by words and without counting the results as recalled: for whoever filters afterwards (the
/// recall), which records only what it really uses.
pub fn search_without_recording(db: &mut Connection, text: &str, o: &SearchOptions) -> Result<Vec<SearchResult>> {
    Ok(search_base(db, text, o, None, vectors::SEARCH_SIMILARITY, FUSION, false, false, false)?.0)
}

/// `search` with another minimum similarity and another fusion (to calibrate them).
/// Like `search`, without counting the results as recalled: for looking (the viewer).
pub fn search_without_recording_with(db: &mut Connection, text: &str, o: &SearchOptions, model: Option<&Model>) -> Result<Vec<SearchResult>> {
    Ok(search_base(db, text, o, model, vectors::SEARCH_SIMILARITY, FUSION, false, true, false)?.0)
}

pub fn search_with(
    db: &mut Connection,
    text: &str,
    o: &SearchOptions,
    model: Option<&Model>,
    min_similarity: f32,
    chosen_fusion: Fusion,
) -> Result<Vec<SearchResult>> {
    Ok(search_base(db, text, o, model, min_similarity, chosen_fusion, true, false, false)?.0)
}

#[allow(clippy::too_many_arguments)]
fn search_base(
    db: &mut Connection,
    text: &str,
    o: &SearchOptions,
    model: Option<&Model>,
    min_similarity: f32,
    chosen_fusion: Fusion,
    record: bool,
    with_meaning: bool,
    explain: bool,
) -> Result<(Vec<SearchResult>, SearchCounts)> {
    // What passed every threshold (before the limit) and the near misses by meaning.
    let (mut v, passed, near) = search_inner(db, text, o, model, min_similarity, chosen_fusion, record, with_meaning)?;
    if explain {
        split_words(db, text, o, &mut v)?;
    } else {
        for r in &mut v {
            r.explain = None;
        }
    }
    let counts = SearchCounts {
        tokens: 0,
        candidates_seen: passed + near,
        returned: v.len(),
        dropped_by_limit: passed.saturating_sub(v.len()),
        dropped_by_threshold: near,
        dropped_by_other_day: 0,
    };
    Ok((v, counts))
}

/// The search itself: the results, how many passed every threshold (before the limit) and how many
/// were near misses by meaning.
#[allow(clippy::too_many_arguments)]
fn search_inner(
    db: &mut Connection,
    text: &str,
    o: &SearchOptions,
    model: Option<&Model>,
    min_similarity: f32,
    chosen_fusion: Fusion,
    record: bool,
    with_meaning: bool,
) -> Result<(Vec<SearchResult>, usize, usize)> {
    let tags: Vec<String> = o.tags.iter().map(|t| t.trim().trim_start_matches('#').to_lowercase()).collect();
    let has_tags = |m: &Memory| tags.iter().all(|t| m.tags.contains(t));
    let filtering = !tags.is_empty();
    let want = CANDIDATES.max(o.limit);

    // The tags filter before each lane's cut (see `filtered_lane`): otherwise a tagged memory past
    // the first `want` by words or by meaning was never looked at.
    let word_hits: Vec<(Memory, usize, f64)> = filtered_lane(want, filtering, |k| by_words(db, text, o, k), |(m, _, _)| has_tags(m))?;
    let ids: Vec<String> = word_hits.iter().map(|x| x.0.id.clone()).collect();
    if with_meaning && let Some(cosines) = tagged_cosines(db, text, o, &ids, filtering, &has_tags)? {
        let floor = std::env::var("OMOIKANE_CALIBRAR_SUELO").ok().and_then(|v| v.parse::<f32>().ok()).unwrap_or(GEMMA_FLOOR);
        let (v, near) = with_gemma(db, text, word_hits, cosines, floor, filtering, &has_tags)?;
        let passed = v.len();
        return Ok((rank(db, v, o, record)?, passed, near));
    }
    let meaning_hits: Vec<(Memory, f32)> = match model {
        // Ask for all of them (-1): the threshold only applies to what doesn't also come up by words.
        Some(model) if !text.trim().is_empty() => {
            filtered_lane(want, filtering, |k| vectors::similar_in(db, model, text, &o.scope, o.kind, -1.0, k), |(m, _)| has_tags(m))?
        }
        _ => Vec::new(),
    };

    // Near misses: only by meaning and a little below the threshold (`SearchCounts`).
    let near = meaning_hits
        .iter()
        .filter(|(m, s)| *s < min_similarity && *s >= min_similarity - NEAR_MISS && !word_hits.iter().any(|(p, _, _)| p.id == m.id))
        .count();
    // RRF: each list contributes 1 / (k + rank). What shows up in both adds both.
    let mut fused: Vec<SearchResult> = Vec::new();
    // `relevance`: Some for the words lane (its BM25 plus coverage), None for the meaning lane.
    let mut add = |m: &Memory, pos: usize, sim: Option<f32>, weight: f64, n: usize, relevance: Option<f64>| {
        let contribution = weight / (RRF_K + pos as f64 + 1.0);
        let i = match fused.iter().position(|r| r.memory.id == m.id) {
            Some(i) => i,
            None => {
                fused.push(SearchResult {
                    memory: m.clone(),
                    score: 0.0,
                    similarity: None,
                    matched_words: n,
                    explain: Some(Explain::new(chosen_fusion)),
                });
                fused.len() - 1
            }
        };
        let r = &mut fused[i];
        r.score += contribution;
        r.similarity = r.similarity.or(sim);
        if let Some(e) = &mut r.explain {
            match (relevance, sim) {
                (Some(rel), _) => e.words = Explain::words(pos + 1, rel, n, contribution),
                (None, Some(s)) => e.meaning = Some(MeaningLane { model: "static", similarity: s, floor: min_similarity, contribution }),
                (None, None) => {}
            }
        }
    };
    if let Fusion::Blend { weight, min_similarity: min_sim } = chosen_fusion {
        let best = word_hits.iter().map(|x| x.2).fold(f64::MIN, f64::max).max(1e-9);
        let mut v: Vec<SearchResult> = word_hits
            .iter()
            .enumerate()
            .map(|(i, (m, n, r))| SearchResult {
                memory: m.clone(),
                score: r / best,
                similarity: None,
                matched_words: *n,
                explain: Some(Explain { words: Explain::words(i + 1, *r, *n, r / best), ..Explain::new(chosen_fusion) }),
            })
            .collect();
        for (m, s) in &meaning_hits {
            let extra = weight * f64::from((*s - min_sim).max(0.0));
            let lane = Some(MeaningLane { model: "static", similarity: *s, floor: min_similarity, contribution: extra });
            match v.iter_mut().find(|r| r.memory.id == m.id) {
                Some(r) => {
                    r.score += extra;
                    r.similarity = Some(*s);
                    if let Some(e) = &mut r.explain {
                        e.meaning = lane;
                    }
                }
                None if *s >= min_similarity => v.push(SearchResult {
                    memory: m.clone(),
                    score: extra,
                    similarity: Some(*s),
                    matched_words: 0,
                    explain: Some(Explain { meaning: lane, ..Explain::new(chosen_fusion) }),
                }),
                None => {}
            }
        }
        let passed = v.len();
        return Ok((rank(db, v, o, record)?, passed, near));
    }
    for (i, (m, n, r)) in word_hits.iter().enumerate() {
        add(m, i, None, 1.0, *n, Some(*r));
    }
    // What comes up by words and by meaning adds both positions. What only the vector brings
    // gets in only if it is really similar: with a static model, any text is somewhat similar
    // to any other (above all in the same language) and without this filter everything returns noise.
    let n_words = word_hits.len();
    for (i, (m, s)) in meaning_hits.iter().enumerate() {
        let also_by_words = word_hits.iter().any(|(p, _, _)| p.id == m.id);
        match chosen_fusion {
            Fusion::Rrf { vector_weight } => {
                if *s >= min_similarity || also_by_words {
                    add(m, i, Some(*s), vector_weight, 0, None);
                }
            }
            Fusion::Blend { .. } => unreachable!(),
            Fusion::Fallback | Fusion::Reserve { .. } => {
                if also_by_words {
                    add(m, 0, Some(*s), 0.0, 0, None); // only records the similarity, without moving the order
                } else if *s >= min_similarity {
                    add(m, n_words + i, Some(*s), 1.0, 0, None);
                }
            }
        }
    }
    let passed = fused.len();
    if let Fusion::Reserve { slots, min_similarity: min_sim } = chosen_fusion {
        // What the vector sees as very similar (whether it came up lower by words or not), if it passes `min_similarity`.
        let vector_close: Vec<SearchResult> = fused.iter().filter(|r| r.similarity.is_some_and(|s| s >= min_sim)).cloned().collect();
        if !vector_close.is_empty() {
            let mut v = rank(db, fused, &SearchOptions { limit: usize::MAX, ..o.clone() }, false)?;
            let cut = o.limit.saturating_sub(slots.min(vector_close.len()));
            let mut top: Vec<SearchResult> = v.drain(..cut.min(v.len())).collect();
            let mut extra: Vec<SearchResult> = vector_close.into_iter().filter(|r| !top.iter().any(|a| a.memory.id == r.memory.id)).collect();
            extra.sort_by(|a, b| b.similarity.unwrap_or(0.0).total_cmp(&a.similarity.unwrap_or(0.0)));
            // These keep the score from before the adjustments: they are placed by similarity.
            top.extend(extra.into_iter().take(o.limit - top.len()).map(|mut r| {
                if let Some(e) = &mut r.explain {
                    e.base = r.score;
                    e.reserved_slot = true;
                }
                r
            }));
            for r in v {
                if top.len() >= o.limit {
                    break;
                }
                if !top.iter().any(|a| a.memory.id == r.memory.id) {
                    top.push(r);
                }
            }
            if record {
                record_recalled(db, top.iter().map(|r| r.memory.id.as_str()), o.scope.project())?;
            }
            return Ok((top, passed, near));
        }
    }
    Ok((rank(db, fused, o, record)?, passed, near))
}

/// How much words weigh next to meaning: EmbeddingGemma's cosine plus this weight times the
/// score by words (divided by the best's) to the fourth power, so it only counts close to
/// the best. Short queries (`SHORT_QUERY_WORDS` words or fewer) are keywords, as in a search engine:
/// there words weigh more. Chosen with the 250 blind questions of `omoikane-bench`, tuning
/// with half and checking with the other: with 3,000 notes, the first hit goes from 0.94 / 0.85 /
/// 0.09 (keywords / questions / paraphrases, words only) to 0.92 / 0.89 / 0.55.
const WORDS_WEIGHT: f64 = 0.05;
const SHORT_WORDS_WEIGHT: f64 = 0.3;
pub const SHORT_QUERY_WORDS: usize = 5;
/// How long a search waits for the meaning service before going on with words only.
const MEANING_BUDGET: std::time::Duration = std::time::Duration::from_millis(1500);

/// EmbeddingGemma's cosines of the query with the memories in scope, if the model is
/// on and installed, the database has vectors for almost everything and the service answers in time.
/// The service compares them, as it has the model and the vectors in memory: the `CANDIDATES` most
/// similar and the cosine of those the words brought (`ids`).
/// The `k` most similar, and how many of those came back (fewer than `k`: there are no more).
fn cosines_for(db: &Connection, text: &str, o: &SearchOptions, ids: &[String], k: usize) -> Option<(Vec<(String, f32)>, usize)> {
    if text.trim().is_empty() || !crate::meaning::in_use(db) {
        return None;
    }
    let path = db.path().filter(|r| !r.is_empty()).map(std::path::PathBuf::from)?;
    let p = crate::meaning::similar(&path, text, &o.scope, o.kind, k, ids, MEANING_BUDGET)?;
    let top = p.top.len();
    let mut v = p.top;
    for x in p.requested {
        if !v.iter().any(|y| y.0 == x.0) {
            v.push(x);
        }
    }
    Some((v, top))
}

/// `cosines_for`, and with a tags filter, asking for more while fewer than `CANDIDATES` of the most
/// similar carry the tags and the service had more to give: `with_gemma` only looks at the first
/// `CANDIDATES` tagged ones. If a wider request doesn't arrive in time, what already came is used.
fn tagged_cosines(
    db: &Connection,
    text: &str,
    o: &SearchOptions,
    ids: &[String],
    filtering: bool,
    has_tags: &dyn Fn(&Memory) -> bool,
) -> Result<Option<Vec<(String, f32)>>> {
    let mut k = CANDIDATES.max(o.limit);
    let Some((mut v, mut top)) = cosines_for(db, text, o, ids, k) else { return Ok(None) };
    if filtering {
        let mut q = db.prepare(&format!("SELECT {COLUMNS} FROM memory m WHERE m.id = ?1"))?;
        loop {
            let mut tagged = 0;
            for (id, _) in &v[..top] {
                if q.query_row([id], from_row).optional()?.is_some_and(|m| has_tags(&m)) {
                    tagged += 1;
                }
            }
            if tagged >= CANDIDATES || top < k {
                break;
            }
            k = k.saturating_mul(4);
            let Some(wider) = cosines_for(db, text, o, ids, k) else { break };
            (v, top) = wider;
        }
    }
    Ok(Some(v))
}

/// A lane's candidates with a filter applied before its cut: asks `fetch` for `want` and, while
/// `filtering` leaves fewer than `want` and the lane had more to give (it returned all it was asked
/// for), for four times as many. Without a filter it is a single call, as before.
fn filtered_lane<T>(want: usize, filtering: bool, mut fetch: impl FnMut(usize) -> Result<Vec<T>>, keep: impl Fn(&T) -> bool) -> Result<Vec<T>> {
    let mut k = want;
    loop {
        let raw = fetch(k)?;
        let exhausted = raw.len() < k;
        let mut kept: Vec<T> = raw.into_iter().filter(|x| keep(x)).collect();
        if !filtering || exhausted || kept.len() >= want {
            kept.truncate(want);
            return Ok(kept);
        }
        k = k.saturating_mul(4);
    }
}

/// What only meaning brings (without any query word) gets in if its cosine reaches
/// this. Without it the search with a model never came back empty and, with 3,000 unrelated notes in scope,
/// put an unrelated one first in 84 of 1,161 real messages versus 39 without the model
/// (`4-valor.md`). Calibrated on 1-nov-2026 with the 1,161 real messages over their database plus 3,000 English
/// notes (`omoi-revision-12/fix-politica.md`), tuning with the even ones and checking with the
/// odd ones: with 0.35, a first result with no word goes from 21 % to 6 % of messages (almost all
/// chit-chat that asks for nothing: «me encanta» → a 3D printing note) and the search comes back empty in
/// 4 %; in the benchmark's 250 questions and the 540 cases in English, Spanish, Catalan and with typos
/// no first hit changes (the right one with no words is around 0.6; its 5th percentile, 0.50). With 0.4
/// own memories that were relevant were already dropped (0.38: «¿ya se me puede considerar micro
/// influencer?» → the 10,000 followers).
pub const GEMMA_FLOOR: f32 = 0.35;

/// The fusion with EmbeddingGemma: candidates by words and the most similar by meaning, each
/// with its cosine plus the weight of its words (see `WORDS_WEIGHT`). Also how many that only
/// meaning brings were near misses (below `floor` by less than `NEAR_MISS`).
fn with_gemma(
    db: &Connection,
    text: &str,
    word_hits: Vec<(Memory, usize, f64)>,
    cosines: Vec<(String, f32)>,
    floor: f32,
    filtering: bool,
    has_tags: &dyn Fn(&Memory) -> bool,
) -> Result<(Vec<SearchResult>, usize)> {
    let query_words = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).count();
    let weight = if query_words <= SHORT_QUERY_WORDS { SHORT_WORDS_WEIGHT } else { WORDS_WEIGHT };
    let cosine: std::collections::HashMap<&str, f32> = cosines.iter().map(|(id, c)| (id.as_str(), *c)).collect();
    let best = word_hits.iter().map(|x| x.2).fold(f64::MIN, f64::max).max(1e-9);
    let lane = |c: f32| Some(MeaningLane { model: "embeddinggemma", similarity: c, floor, contribution: f64::from(c) });
    let mut v: Vec<SearchResult> = word_hits
        .into_iter()
        .enumerate()
        .map(|(i, (m, n, r))| {
            let c = cosine.get(m.id.as_str()).copied();
            let by_words = weight * (r / best).max(0.0).powi(4);
            let score = f64::from(c.unwrap_or(0.0)) + by_words;
            let explain = Explain { fusion: "gemma", words: Explain::words(i + 1, r, n, by_words), meaning: c.and_then(lane), ..Default::default() };
            SearchResult { memory: m, score, similarity: c, matched_words: n, explain: Some(explain) }
        })
        .collect();
    let mut q = db.prepare(&format!("SELECT {COLUMNS} FROM memory m WHERE m.id = ?1"))?;
    let mut near = 0;
    // With a tags filter, only the tagged ones take one of the `CANDIDATES` places (see `tagged_cosines`).
    let mut looked = 0;
    for (id, c) in &cosines {
        if looked >= CANDIDATES {
            break;
        }
        let tagged = if filtering {
            match q.query_row([id], from_row).optional()? {
                Some(m) if has_tags(&m) => Some(m),
                _ => continue,
            }
        } else {
            None
        };
        looked += 1;
        if *c < floor - NEAR_MISS || v.iter().any(|r| r.memory.id == *id) {
            continue;
        }
        let m = match tagged {
            Some(m) => m,
            None => q.query_row([id], from_row)?,
        };
        if *c < floor {
            near += 1;
        } else {
            let explain = Explain { fusion: "gemma", meaning: lane(*c), ..Default::default() };
            v.push(SearchResult { memory: m, score: f64::from(*c), similarity: Some(*c), matched_words: 0, explain: Some(explain) });
        }
    }
    Ok((v, near))
}

/// How many candidates `search_as_of` looks at first before keeping those that held that day (and
/// four times as many each time those are not enough and there were more).
const AS_OF_CANDIDATES: usize = 200;

/// `search` keeping only what held on `day` (`YYYY-MM-DD`, see `validity`): "what held on day X".
/// A memory without dates counts as holding. The not-holding-today penalty doesn't apply (the
/// question is about that day), and only what is returned is recorded as recalled.
pub fn search_as_of(db: &mut Connection, text: &str, o: &SearchOptions, model: Option<&Model>, day: &str) -> Result<Vec<SearchResult>> {
    Ok(search_as_of_counted(db, text, o, model, Some(day), false)?.0)
}

/// The search behind `omoi search` and MCP `search`: with `day`, only what held that day
/// (`search_as_of`); without it, `search_counted`. `explain` takes each score apart as
/// `search_explained_counted`.
pub fn search_as_of_counted(
    db: &mut Connection,
    text: &str,
    o: &SearchOptions,
    model: Option<&Model>,
    day: Option<&str>,
    explain: bool,
) -> Result<(Vec<SearchResult>, SearchCounts)> {
    let Some(day) = day else {
        return search_base(db, text, o, model, vectors::SEARCH_SIMILARITY, FUSION, true, true, explain);
    };
    // Widened until enough held that day or the search has nothing more to give (it returned fewer than
    // asked for): with a fixed cut, what held that day past the first 200 was never seen.
    let mut wide = SearchOptions { limit: AS_OF_CANDIDATES.max(o.limit), ..o.clone() };
    let (all, counts) = loop {
        let (all, counts) = search_base(db, text, &wide, model, vectors::SEARCH_SIMILARITY, FUSION, false, true, explain)?;
        let held = all.iter().filter(|r| crate::validity::holds_on(r.memory.valid.as_ref(), day)).count();
        if held >= o.limit || all.len() < wide.limit {
            break (all, counts);
        }
        wide.limit = wide.limit.saturating_mul(4);
    };
    let seen = all.len();
    let today = crate::validity::today(db)?;
    let mut v: Vec<SearchResult> = all
        .into_iter()
        .filter(|r| crate::validity::holds_on(r.memory.valid.as_ref(), day))
        .map(|mut r| {
            // The question is about that day: undo the not-holding-today penalty.
            if !crate::validity::holds_on(r.memory.valid.as_ref(), &today) {
                r.score /= crate::validity::NOT_NOW_FACTOR;
                if let Some(a) = r.explain.as_mut().and_then(|e| e.adjustments.as_mut()) {
                    a.not_now = 1.0;
                }
            }
            r
        })
        .collect();
    let other_days = seen - v.len();
    v.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| b.memory.id.cmp(&a.memory.id)));
    let held = v.len();
    v.truncate(o.limit);
    record_recalled(db, v.iter().map(|r| r.memory.id.as_str()), o.scope.project())?;
    let counts = SearchCounts {
        returned: v.len(),
        dropped_by_limit: held - v.len() + counts.dropped_by_limit,
        dropped_by_other_day: other_days,
        ..counts
    };
    Ok((v, counts))
}

/// Recency, pinned and inferred, final order, limit and, if due, record them as recalled.
fn rank(db: &mut Connection, mut results: Vec<SearchResult>, o: &SearchOptions, record: bool) -> Result<Vec<SearchResult>> {
    // The contradicted ones waiting for the person (`verdicts::on_hold`), quite a bit lower.
    let waiting = crate::verdicts::on_hold(db)?;
    // What doesn't hold today (`validity`) still comes up, behind: it may be what was asked.
    let today = crate::validity::today(db)?;
    let mut days = db.prepare("SELECT julianday('now') - julianday(?1)")?;
    for r in &mut results {
        let d: f64 = days.query_row([&r.memory.updated_at], |f| f.get(0)).unwrap_or(0.0);
        let recency = 1.0 / (1.0 + d.max(0.0) / RECENCY_DAYS);
        let pinned = if r.memory.pinned { PINNED_BOOST } else { 1.0 };
        // What an agent only inferred, without anyone saying or proving it, a bit behind
        // (`evidence`); one verified by a person not, even if it was inferred.
        let inferred = if r.memory.verified.is_none() && crate::evidence::only_inferred(&r.memory.evidence) { crate::evidence::INFERRED_FACTOR } else { 1.0 };
        let on_hold = if waiting.contains(&r.memory.id) { crate::verdicts::ON_HOLD_FACTOR } else { 1.0 };
        let now = if crate::validity::holds_on(r.memory.valid.as_ref(), &today) { 1.0 } else { crate::validity::NOT_NOW_FACTOR };
        if let Some(e) = &mut r.explain {
            e.base = r.score;
            e.adjustments = Some(Adjustments { pinned, inferred, on_hold, not_now: now, recency: 1.0 + RECENCY_BOOST * recency, age_days: d.max(0.0) });
        }
        r.score *= pinned * inferred * on_hold * now * (1.0 + RECENCY_BOOST * recency);
    }
    drop(days);
    results.sort_by(|a, b| b.score.total_cmp(&a.score).then_with(|| b.memory.id.cmp(&a.memory.id)));
    results.truncate(o.limit);
    if record {
        record_recalled(db, results.iter().map(|r| r.memory.id.as_str()), o.scope.project())?;
    }
    Ok(results)
}

/// Takes the words lane's coverage out of its relevance, the same way `by_words` added it. Only
/// for `--explain`: it costs one count per query word, which the search itself doesn't need again.
fn split_words(db: &Connection, text: &str, o: &SearchOptions, results: &mut [SearchResult]) -> Result<()> {
    if !results.iter().any(|r| r.explain.as_ref().is_some_and(|e| e.words.is_some())) {
        return Ok(());
    }
    let terms = terms(text);
    let idf = if std::env::var("OMOIKANE_CALIBRAR_COB_IDF").is_ok_and(|x| x == "0") { None } else { Some(term_idf(db, &terms, o)?) };
    for r in results {
        let Some(w) = r.explain.as_mut().and_then(|e| e.words.as_mut()) else { continue };
        let c = match &idf {
            Some(idf) => idf_coverage(&terms, &r.memory, idf),
            None => coverage(&terms, &r.memory),
        };
        w.coverage = c;
        w.bm25 -= c;
    }
    Ok(())
}

/// Candidates by words, from best to worst (BM25 plus coverage, which breaks ties when BM25 can't
/// tell, as happens with few memories), with how many query words each one has: at most `k`.
fn by_words(db: &Connection, text: &str, o: &SearchOptions, k: usize) -> Result<Vec<(Memory, usize, f64)>> {
    let Some(query) = fts_query(text) else { return Ok(Vec::new()) };
    let terms = terms(text);
    // First only the `n` and the score, and then the rows of those that remain: with the columns in the
    // same query, SQLite read in full (with its content) every memory that had any word
    // before sorting. The order and the cut are the same: the same query, with fewer columns. If
    // everything is visible (`sees_all`) and no kind is asked for, it doesn't even need to be joined with `memory`.
    let joined = format!(
        "SELECT m.n, -bm25(memory_fts, {BM25_WEIGHTS}) AS relevancia
         FROM memory_fts JOIN memory m {} ON m.n = memory_fts.rowid
         WHERE memory_fts MATCH ?1
           AND {}
           AND (?2 IS NULL OR m.kind = ?2)
         ORDER BY bm25(memory_fts, {BM25_WEIGHTS}) LIMIT ?3",
        scope_index_hint(db),
        o.scope.sql()
    );
    let alone = format!(
        "SELECT rowid, -bm25(memory_fts, {BM25_WEIGHTS}) AS relevancia
         FROM memory_fts
         WHERE memory_fts MATCH ?1 AND ?2 IS NULL
         ORDER BY bm25(memory_fts, {BM25_WEIGHTS}) LIMIT ?3"
    );
    let mut q = db.prepare(if o.kind.is_none() && sees_all(db, &o.scope) { &alone } else { &joined })?;
    let ranked: Vec<(i64, f64)> = q
        .query_map(params![query, o.kind.map(Kind::as_str), k as i64], |f| Ok((f.get(0)?, f.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    let mut row = db.prepare(&format!("SELECT {COLUMNS} FROM memory m WHERE m.n = ?1"))?;
    let mut v: Vec<(Memory, f64)> =
        ranked.into_iter().map(|(n, r)| Ok((row.query_row([n], from_row)?, r))).collect::<rusqlite::Result<_>>()?;
    // With IDF, one more paraphrase out of 70 in first place and better MRR, without losing anything in 310
    // blind questions; `OMOIKANE_CALIBRAR_COB_IDF=0` goes back to unweighted coverage.
    if !std::env::var("OMOIKANE_CALIBRAR_COB_IDF").is_ok_and(|x| x == "0") {
        let idf = term_idf(db, &terms, o)?;
        for (m, r) in &mut v {
            *r += idf_coverage(&terms, m, &idf);
        }
    } else {
        for (m, r) in &mut v {
            *r += coverage(&terms, m);
        }
    }
    v.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| b.0.id.cmp(&a.0.id)));
    Ok(v.into_iter().map(|(m, r)| { let n = match_count(&terms, &m); (m, n, r) }).collect())
}

/// What the search and the recall return counts as recalled: it is used for ranking and, later
/// on, to propose deleting what never comes up. With `project` (a search made from a
/// project), it is also added to `memory_use`: from which projects each memory is used (the recall
/// adds it when its record expires, see `recall::on_session_start`).
pub fn record_recalled<'a>(db: &mut Connection, ids: impl Iterator<Item = &'a str>, project: Option<i64>) -> Result<()> {
    let ids: Vec<&str> = ids.collect();
    if ids.is_empty() {
        return Ok(());
    }
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    record_recalled_in(&tx, &ids, project)?;
    tx.commit()?;
    Ok(())
}

/// What `record_recalled` does, inside a transaction that is already open (the recall joins it with
/// its record: one write turn per message instead of two).
pub fn record_recalled_in(tx: &Connection, ids: &[&str], project: Option<i64>) -> Result<()> {
    {
        let mut u = tx.prepare(&format!(
            "UPDATE memory SET recalled_at = {NOW}, recall_count = recall_count + 1 WHERE id = ?1"
        ))?;
        let mut usage = tx.prepare(&format!(
            "INSERT INTO memory_use(memory_id, project_id, veces, ultima) VALUES (?1, ?2, 1, {NOW})
             ON CONFLICT(memory_id, project_id) DO UPDATE SET veces = veces + 1, ultima = excluded.ultima"
        ))?;
        for id in ids {
            u.execute([id])?;
            if let Some(p) = project {
                usage.execute(params![id, p])?;
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_query() {
        assert_eq!(
            fts_query("fallo de autenticación").unwrap(),
            // From 6 letters on, also the stem: «autenticaci*» finds «autenticaciones».
            r#""fallo" OR "fallo"* OR "autenticación" OR "autenticaci"*"#
        );
        // FTS5 syntax doesn't get through: quotes, NEAR, parentheses, colons…
        // «or» and «y» are stopwords: they are removed.
        assert_eq!(
            fts_query(r#"title:"x" OR (NEAR y) z"#).unwrap(),
            r#""title" OR "title"* OR "x" OR "near" OR "near"* OR "z""#
        );
        assert_eq!(
            fts_query("para qué es esto").unwrap(),
            r#""para" OR "para"* OR "qué" OR "qué"* OR "es" OR "esto" OR "esto"*"#
        );
        assert!(fts_query(" ¿?¡! ").is_none());
    }

    #[test]
    fn token_estimate_and_counts_line() {
        assert_eq!(estimate_tokens(""), 0);
        assert_eq!(estimate_tokens("abcd"), 1);
        assert_eq!(estimate_tokens("abcde"), 2);
        // Characters, not bytes: «ñ» counts once.
        assert_eq!(estimate_tokens("ññññ"), 1);
        let c = SearchCounts { tokens: 0, candidates_seen: 23, returned: 10, dropped_by_limit: 12, dropped_by_threshold: 1, dropped_by_other_day: 0 }.with_tokens(&"x".repeat(4000));
        assert_eq!(c.tokens, 1000);
        assert_eq!(
            c.line(),
            "Search: 10 returned (~1000 tokens) of 23 candidates; left out: 12 over the limit (a higher `limit` shows them), 1 just below the similarity threshold."
        );
        let c = SearchCounts { tokens: 50, candidates_seen: 2, returned: 2, ..Default::default() };
        assert_eq!(c.line(), "Search: 2 returned (~50 tokens) of 2 candidates; nothing left out.");
    }

    #[test]
    fn coverage_without_accents_and_by_prefix() {
        let m = Memory {
            id: "X".into(),
            kind: Kind::Gotcha,
            title: "Bug en auth".into(),
            content: "Fallo de autenticación al renovar tokens".into(),
            tags: vec!["login".into()],
            ..Memory::default()
        };
        assert_eq!(coverage(&terms("fallo autenticacion"), &m), 1.0);
        assert_eq!(coverage(&terms("token caducado"), &m), 0.5);
        assert_eq!(coverage(&terms("receta"), &m), 0.0);
    }

    /// 1.21: `OMOIKANE_CALIBRAR_RAIZ` under 3 is taken as 3: with 1, a one-letter word subtracted 2 from 1
    /// (a panic in debug builds); with 2, a two-letter word left an empty stem.
    #[test]
    fn stem_calibration_has_a_floor() {
        for min in [1, 2, 3] {
            assert_eq!(stem_from("a", min), None);
            assert_eq!(stem_from("ab", min), None);
            assert_eq!(stem_from("abc", min).as_deref(), Some("a"));
        }
        assert_eq!(stem_from("reinicia", 0), None);
        assert_eq!(stem_from("reinicia", STEM_MIN_LEN).as_deref(), Some("reinic"));
        assert_eq!(stem_from("hola", STEM_MIN_LEN), None);
    }

    /// 1.21: a filtered lane asks for more while the filter leaves too few and there were more; without
    /// a filter, a single call as before.
    #[test]
    fn filtered_lane_widens_until_filled_or_exhausted() {
        let all: Vec<usize> = (0..1000).collect();
        let asked = std::cell::RefCell::new(Vec::new());
        let fetch = |k: usize| -> Result<Vec<usize>> {
            asked.borrow_mut().push(k);
            Ok(all.iter().copied().take(k).collect())
        };
        // Only multiples of 50: 3 among the first 100, 20 in all.
        let v = filtered_lane(10, true, fetch, |x| x % 50 == 0).unwrap();
        assert_eq!(v, [0, 50, 100, 150, 200, 250, 300, 350, 400, 450]);
        // Fewer than asked for in all: everything there is.
        let v = filtered_lane(40, true, fetch, |x| x % 50 == 0).unwrap();
        assert_eq!(v.len(), 20);
        asked.borrow_mut().clear();
        let v = filtered_lane(10, false, fetch, |_| true).unwrap();
        assert_eq!((v.len(), asked.borrow().as_slice()), (10, [10].as_slice()));
    }
}
