use std::{
    cell::OnceCell,
    collections::{HashMap, VecDeque},
    rc::{Rc, Weak},
    sync::LazyLock,
};

use syntect::{
    easy::HighlightLines,
    highlighting::{HighlightState, Theme, ThemeSet},
    parsing::{ParseState, SyntaxSet},
};

use crate::style::{Scheme, StyledLine, TextStyle};

static SYNTAXES: LazyLock<SyntaxSet> = LazyLock::new(SyntaxSet::load_defaults_newlines);
static THEMES: LazyLock<ThemeSet> = LazyLock::new(ThemeSet::load_defaults);

// 途中へ飛んだときに、直前の構文状態から読み直す量をほぼ 1 画面に抑える。
const CHUNK_SIZE: usize = 32;
type State = (HighlightState, ParseState);

pub(crate) struct CodeCache {
    scheme: &'static Scheme,
    blocks: HashMap<(String, String), Weak<Block>>,
    pending: VecDeque<(Weak<Block>, usize)>,
}

impl CodeCache {
    pub(crate) fn new(scheme: &'static Scheme) -> Self {
        Self {
            scheme,
            blocks: HashMap::new(),
            pending: VecDeque::new(),
        }
    }

    pub(crate) fn retain_live(&mut self) {
        self.blocks.retain(|_, block| block.strong_count() != 0);
    }

    pub(crate) fn lines(
        &mut self,
        language: &str,
        body: &[&str],
    ) -> impl Iterator<Item = CodeLine> + use<> {
        let prefix = body[..body.len().min(CHUNK_SIZE)].join("\n");
        let entry = self
            .blocks
            .entry((language.to_owned(), prefix))
            .or_default();
        let previous = entry.upgrade();
        let shared = previous
            .as_ref()
            .map_or(0, |block| block.common_prefix(body));
        let block = match previous {
            Some(block) if shared == body.len() && shared == block.len() => block,
            previous => {
                // 変更行以降は同じ文字列でも構文状態が変わりうるので、先頭の一致部分だけを共有する。
                let chunks = previous
                    .as_ref()
                    .map_or(&[][..], |block| &block.chunks[..shared / CHUNK_SIZE]);
                let block = Rc::new(Block::new(language, self.scheme, body, chunks));
                *entry = Rc::downgrade(&block);
                if block.chunks.len() > 1 {
                    self.pending.push_back((entry.clone(), 0));
                }
                block
            }
        };
        (0..body.len()).map(move |index| CodeLine {
            block: block.clone(),
            index,
        })
    }

    pub(crate) fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    pub(crate) fn prefetch(&mut self) {
        while let Some((job, index)) = self.pending.front_mut() {
            if let Some(block) = job.upgrade()
                && *index + 1 < block.chunks.len()
            {
                block.checkpoint(*index);
                *index += 1;
                return;
            }
            self.pending.pop_front();
        }
    }
}

#[derive(Clone)]
pub(crate) struct CodeLine {
    block: Rc<Block>,
    index: usize,
}

struct Block {
    language: String,
    scheme: &'static Scheme,
    source: String,
    offsets: Vec<usize>,
    chunks: Vec<Rc<Chunk>>,
}

#[derive(Default)]
struct Chunk {
    end: OnceCell<State>,
    lines: OnceCell<Vec<StyledLine>>,
}

impl Block {
    fn new(language: &str, scheme: &'static Scheme, body: &[&str], prefix: &[Rc<Chunk>]) -> Self {
        let mut chunks = Vec::with_capacity(body.len().div_ceil(CHUNK_SIZE));
        chunks.extend_from_slice(prefix);
        chunks.resize_with(body.len().div_ceil(CHUNK_SIZE), Rc::default);
        let mut offsets = Vec::with_capacity(body.len() + 1);
        offsets.push(0);
        for line in body {
            offsets.push(offsets.last().unwrap() + line.len() + 1);
        }
        Self {
            language: language.to_owned(),
            scheme,
            source: body.join("\n"),
            offsets,
            chunks,
        }
    }

    fn common_prefix(&self, body: &[&str]) -> usize {
        body.iter()
            .take(self.len())
            .enumerate()
            .take_while(|&(i, line)| self.text(i) == *line)
            .count()
    }

    fn len(&self) -> usize {
        self.offsets.len() - 1
    }

    fn text(&self, index: usize) -> &str {
        &self.source[self.offsets[index]..self.offsets[index + 1] - 1]
    }

    fn theme(&self) -> &'static Theme {
        &THEMES.themes[self.scheme.syntax_theme]
    }

    fn highlighter(&self, index: usize) -> HighlightLines<'static> {
        if index == 0 {
            let syntax = SYNTAXES
                .find_syntax_by_token(&self.language)
                .unwrap_or_else(|| SYNTAXES.find_syntax_plain_text());
            return HighlightLines::new(syntax, self.theme());
        }
        let (highlight, parse) = self.chunks[index - 1].end.get().unwrap();
        HighlightLines::from_state(self.theme(), highlight.clone(), parse.clone())
    }

    fn checkpoint(&self, index: usize) {
        self.chunks[index].end.get_or_init(|| {
            let mut highlighter = self.highlighter(index);
            for row in index * CHUNK_SIZE..(index + 1) * CHUNK_SIZE {
                let _ = highlighter.highlight_line(self.text(row), &SYNTAXES);
            }
            highlighter.state()
        });
    }

    fn highlight(&self, index: usize) -> Vec<StyledLine> {
        let mut start = index;
        while start > 0 && self.chunks[start - 1].end.get().is_none() {
            start -= 1;
        }
        for i in start..index {
            self.checkpoint(i);
        }
        let mut highlighter = self.highlighter(index);
        let end = ((index + 1) * CHUNK_SIZE).min(self.len());
        let mut lines = Vec::with_capacity(end - index * CHUNK_SIZE);
        for row in index * CHUNK_SIZE..end {
            let text = self.text(row);
            let line = match highlighter.highlight_line(text, &SYNTAXES) {
                Ok(ranges) => {
                    let mut line = StyledLine::empty();
                    for (style, text) in ranges {
                        line.push(text, TextStyle::syntect(style.foreground));
                    }
                    line
                }
                Err(_) => StyledLine::styled(text, self.scheme.code()),
            };
            lines.push(line);
        }
        if index + 1 < self.chunks.len() {
            let _ = self.chunks[index].end.set(highlighter.state());
        }
        lines
    }
}

impl CodeLine {
    pub(crate) fn text(&self) -> &str {
        self.block.text(self.index)
    }

    pub(crate) fn styled(&self) -> &StyledLine {
        let index = self.index / CHUNK_SIZE;
        let lines = self.block.chunks[index]
            .lines
            .get_or_init(|| self.block.highlight(index));
        &lines[self.index % CHUNK_SIZE]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sequential(language: &str, body: &[&str], scheme: &Scheme) -> Vec<StyledLine> {
        let syntax = SYNTAXES
            .find_syntax_by_token(language)
            .unwrap_or_else(|| SYNTAXES.find_syntax_plain_text());
        let mut parser = HighlightLines::new(syntax, &THEMES.themes[scheme.syntax_theme]);
        body.iter()
            .map(|text| {
                let mut line = StyledLine::empty();
                for (style, token) in parser.highlight_line(text, &SYNTAXES).unwrap() {
                    line.push(token, TextStyle::syntect(style.foreground));
                }
                line
            })
            .collect()
    }

    #[test]
    fn random_access_matches_sequential_syntax_across_boundaries() {
        let mut body = vec!["let 値 = 1;"; CHUNK_SIZE * 4 + 1];
        body[CHUNK_SIZE - 1] = "/*";
        body[CHUNK_SIZE * 2] = "";
        body[CHUNK_SIZE * 3] = "*/";
        for scheme in [&Scheme::DARK, &Scheme::LIGHT] {
            for language in ["rust", "unknown"] {
                let mut cache = CodeCache::new(scheme);
                let lines = cache.lines(language, &body).collect::<Vec<_>>();
                let expected = sequential(language, &body, scheme);
                assert!(
                    lines
                        .iter()
                        .zip(&body)
                        .all(|(line, text)| line.text() == *text)
                );
                let chunks = &lines[0].block.chunks;
                assert!(chunks.iter().all(|chunk| chunk.end.get().is_none()));
                cache.prefetch();
                assert!(chunks[0].end.get().is_some());
                assert!(chunks.iter().all(|chunk| chunk.lines.get().is_none()));
                assert_eq!(lines.last().unwrap().styled(), expected.last().unwrap());
                assert!(chunks[1].lines.get().is_none());
                for (line, expected) in lines.iter().zip(&expected).rev() {
                    assert_eq!(line.styled(), expected);
                }
            }
        }
    }

    #[test]
    fn edits_only_share_the_unchanged_prefix_with_the_snapshot() {
        let mut cache = CodeCache::new(&Scheme::DARK);
        let mut body = vec!["let x = 10;"; CHUNK_SIZE * 3];
        let old = cache.lines("rust", &body).collect::<Vec<_>>();
        let same = cache.lines("rust", &body).collect::<Vec<_>>();
        assert!(Rc::ptr_eq(&old[0].block, &same[0].block));
        let original = old.last().unwrap().styled().clone();
        body[CHUNK_SIZE + 1] = "/*";
        let new = cache.lines("rust", &body).collect::<Vec<_>>();
        assert!(Rc::ptr_eq(&old[0].block.chunks[0], &new[0].block.chunks[0]));
        while cache.has_pending() {
            cache.prefetch();
        }
        assert_ne!(new.last().unwrap().styled(), &original);
        assert_eq!(old.last().unwrap().styled(), &original);
        let expected = sequential("rust", &body, &Scheme::DARK);
        for (line, expected) in new.iter().zip(&expected) {
            assert_eq!(line.styled(), expected);
        }
    }

    #[test]
    fn discarded_blocks_leave_no_work_or_cached_text() {
        let mut cache = CodeCache::new(&Scheme::DARK);
        let body = vec![""; CHUNK_SIZE + 1];
        let lines = cache.lines("yaml", &body).collect::<Vec<_>>();
        assert!(cache.has_pending());
        drop(lines);
        cache.prefetch();
        cache.retain_live();
        assert!(!cache.has_pending());
        assert!(cache.blocks.is_empty());
    }
}
