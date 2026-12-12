use std::ops::RangeInclusive;

use crossterm::style::{Attribute, Color};
use unicode_width::UnicodeWidthChar;

use crate::renderer::AlertKind;

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::Rgb { r, g, b }
}

// 塗りに載せる文字。塗りの明るさだけで選ぶので、スキームによらない。
const INK_DARK: Color = rgb(0x1E, 0x1E, 0x2E);
const INK_LIGHT: Color = rgb(0xEF, 0xF1, 0xF5);

/// 端末の地色に合わせて選ぶ配色。RGB カラー対応端末を前提にする。ANSI 16 色は
/// 端末テーマによって色味が大きくぶれるため使わない。端末の地色そのものは
/// 塗り替えない。
///
/// pub なフィールドは chrome (ステータス行・ヘルプパネル) が状態に応じて色を
/// 選ぶために使う。本文側は下のスタイルを返すメソッド経由で参照する。
#[derive(Debug)]
pub(crate) struct Scheme {
    pub(crate) gold: Color,  // 見出し (h1-h3)・強調・図の箱
    lavender: Color,         // リストマーカー・図の箱
    teal: Color,             // 引用・図の棒と箱
    pub(crate) green: Color, // コード・図の箱・TIP の alert
    blue: Color,             // リンク・図の線・NOTE の alert
    pub(crate) mauve: Color, // テーブルヘッダ・図の矢じり・IMPORTANT の alert
    pub(crate) rose: Color,  // エラー・図の箱・CAUTION の alert
    pink: Color,             // 図の箱
    sky: Color,              // 図の箱
    yellow: Color,           // WARNING の alert
    pub(crate) grey: Color,  // 記法マーカー・罫線
    faint_grey: Color,       // テーブル罫線・図の棒の空き

    // 検索ハイライトの地色。本文の前景色に使っていない色相を選び、塗った範囲を
    // 本文のどの要素とも読み違えないようにする。ダーク用の search_match は
    // yellow と同じ値だが、yellow は前景色だけで地を塗らないので、面で塗った
    // 検索マッチとは形で見分けられる。
    search_match: Color,
    search_current: Color, // n/N でいま指しているマッチ

    pub(crate) text: Color,    // chrome の主テキスト
    pub(crate) subtext: Color, // chrome の副次テキスト

    // ステータス行の地色。既定は本文の地に近い色で、検索入力中と読み込み
    // 失敗中だけ色相を振る。バーの色そのものが状態を示すので、文字を読む前に
    // どのモードにいるかが分かる。どれも text / subtext とアクセント色が乗る
    // 前提で、同じ程度の明るさにそろえてある。
    pub(crate) status_bg: Color,
    pub(crate) status_bg_search: Color,
    pub(crate) status_bg_error: Color,

    pub(crate) diff_new: DiffPalette,
    pub(crate) diff_old: DiffPalette,

    /// コードブロックに使う syntect のテーマ名。
    pub(crate) syntax_theme: &'static str,

    /// Mermaid の書き手が指定した線と文字の色を、そのまま使う輝度 (WCAG 2 の
    /// 相対輝度) の範囲。この配色が前提にする地色とのコントラスト比がおよそ
    /// 2:1 を下回る色は地に溶けて消えるので、範囲から外してある。
    pub(crate) visible_luminance: RangeInclusive<f32>,
}

/// diff 層の背景色。`line_bg` は変更行全体へうっすら、`emphasis_bg` は行内の
/// 変更 range だけ濃く敷く。`filler_bg` は相手層にだけ行がある位置の空行で、
/// 相手層側の色相を地色へ寄せたもの (新層では削除位置 = 赤系、旧層では追加
/// 位置 = 緑系) にして、そこで行が増減したことを示す。
#[derive(Debug)]
pub(crate) struct DiffPalette {
    pub(crate) line_bg: Color,
    pub(crate) emphasis_bg: Color,
    pub(crate) filler_bg: Color,
}

impl Scheme {
    /// ダーク背景用。Catppuccin Mocha を基にしたパステル調。
    pub(crate) const DARK: Self = Self {
        gold: rgb(0xFF, 0xC6, 0x6D),
        lavender: rgb(0xB4, 0xBE, 0xFE),
        teal: rgb(0x94, 0xE2, 0xD5),
        green: rgb(0xA6, 0xE3, 0xA1),
        blue: rgb(0x89, 0xB4, 0xFA),
        mauve: rgb(0xCB, 0xA6, 0xF7),
        rose: rgb(0xF3, 0x8B, 0xA8),
        pink: rgb(0xF5, 0xC2, 0xE7),
        sky: rgb(0x89, 0xDC, 0xEB),
        yellow: rgb(0xF9, 0xE2, 0xAF),
        grey: rgb(0x6C, 0x70, 0x86),
        faint_grey: rgb(0x58, 0x5B, 0x70),
        search_match: rgb(0xF9, 0xE2, 0xAF),
        search_current: rgb(0xFA, 0xB3, 0x87),
        text: rgb(0xCD, 0xD6, 0xF4),
        subtext: rgb(0xA6, 0xAD, 0xC8),
        status_bg: rgb(0x31, 0x32, 0x44),
        status_bg_search: rgb(0x2B, 0x3A, 0x54),
        status_bg_error: rgb(0x4B, 0x27, 0x33),
        diff_new: DiffPalette {
            line_bg: rgb(18, 52, 26),
            emphasis_bg: rgb(34, 98, 48),
            filler_bg: rgb(44, 22, 22),
        },
        diff_old: DiffPalette {
            line_bg: rgb(62, 26, 26),
            emphasis_bg: rgb(116, 44, 44),
            filler_bg: rgb(22, 42, 26),
        },
        syntax_theme: "base16-ocean.dark",
        // 地色 #1E1E2E を前提にした下限。
        visible_luminance: 0.08..=1.0,
    };

    /// ライト背景用。DARK と同じ色相を、明るい地で読める濃さまで落としてある。
    /// 文字に使う色は、白地とのコントラスト比が 5.5:1 以上になる。
    pub(crate) const LIGHT: Self = Self {
        gold: rgb(0x9A, 0x52, 0x00),
        lavender: rgb(0x4F, 0x58, 0xCF),
        teal: rgb(0x0B, 0x70, 0x75),
        green: rgb(0x2A, 0x72, 0x19),
        blue: rgb(0x1E, 0x5F, 0xD9),
        mauve: rgb(0x7B, 0x2F, 0xD9),
        rose: rgb(0xC4, 0x10, 0x3A),
        pink: rgb(0xB0, 0x2F, 0x90),
        sky: rgb(0x07, 0x6D, 0x9A),
        yellow: rgb(0x7D, 0x63, 0x00),
        grey: rgb(0x8C, 0x8F, 0xA1),
        faint_grey: rgb(0xAC, 0xB0, 0xBE),
        search_match: rgb(0xFF, 0xD8, 0x66),
        search_current: rgb(0xFF, 0xA6, 0x57),
        text: rgb(0x4C, 0x4F, 0x69),
        subtext: rgb(0x5C, 0x5F, 0x77),
        status_bg: rgb(0xDC, 0xE0, 0xE8),
        status_bg_search: rgb(0xCF, 0xDD, 0xF7),
        status_bg_error: rgb(0xF7, 0xD4, 0xDA),
        diff_new: DiffPalette {
            line_bg: rgb(0xDF, 0xF3, 0xE0),
            emphasis_bg: rgb(0xBD, 0xEB, 0xC5),
            filler_bg: rgb(0xF5, 0xE9, 0xE9),
        },
        diff_old: DiffPalette {
            line_bg: rgb(0xFB, 0xE3, 0xE3),
            emphasis_bg: rgb(0xF7, 0xC6, 0xC6),
            filler_bg: rgb(0xE8, 0xF3, 0xE9),
        },
        syntax_theme: "InspiredGitHub",
        // 白地を前提にした上限。
        visible_luminance: 0.0..=0.45,
    };

    pub(crate) fn marker(&self) -> TextStyle {
        colored(self.grey)
    }

    /// 見出しスタイル。gold なのは h1-h3 だけで、h4 はデフォルト色 bold、
    /// h5-h6 はデフォルト色 dim。「色付きの見出しは h3 まで」という段差で、
    /// bold の有無より確実に深さを見分けられるようにする。h1/h2/h3 の間の
    /// 区別は罫線の長さと余白が担う (renderer 側)。
    pub(crate) fn heading(&self, level: usize) -> TextStyle {
        TextStyle {
            fg: (level <= 3).then_some(self.gold),
            bold: level <= 4,
            dim: level >= 5,
            ..TextStyle::default()
        }
    }

    /// インライン強調 (`**text**`)。見出しと同じ gold bold にそろえて、
    /// 画面内の強調色を増やさない。
    pub(crate) fn strong(&self) -> TextStyle {
        colored_bold(self.gold)
    }

    pub(crate) fn quote(&self) -> TextStyle {
        colored(self.teal)
    }

    pub(crate) fn code(&self) -> TextStyle {
        colored(self.green)
    }

    pub(crate) fn link(&self) -> TextStyle {
        TextStyle {
            fg: Some(self.blue),
            underlined: true,
            ..TextStyle::default()
        }
    }

    pub(crate) fn list_marker(&self) -> TextStyle {
        colored(self.lavender)
    }

    pub(crate) fn table_border(&self) -> TextStyle {
        colored(self.faint_grey)
    }

    pub(crate) fn table_header(&self) -> TextStyle {
        colored_bold(self.mauve)
    }

    /// GitHub の alert の左端に引く棒。色相は GitHub の alert にそろえる。
    /// 地は塗らない。diff 表示の `line_with_bg` は自前の地を持つ span の
    /// 前景色を捨てるので、塗ると変更行で本文の色が消える。
    pub(crate) fn alert_bar(&self, kind: AlertKind) -> TextStyle {
        colored(self.alert_color(kind))
    }

    pub(crate) fn alert_title(&self, kind: AlertKind) -> TextStyle {
        colored_bold(self.alert_color(kind))
    }

    fn alert_color(&self, kind: AlertKind) -> Color {
        match kind {
            AlertKind::Note => self.blue,
            AlertKind::Tip => self.green,
            AlertKind::Important => self.mauve,
            AlertKind::Warning => self.yellow,
            AlertKind::Caution => self.rose,
        }
    }

    pub(crate) fn diagram_line(&self) -> TextStyle {
        colored(self.blue)
    }

    pub(crate) fn diagram_bar(&self) -> TextStyle {
        colored(self.teal)
    }

    pub(crate) fn diagram_bar_track(&self) -> TextStyle {
        colored(self.faint_grey)
    }

    /// 図の箱に `index` 番目に割り当てる色。色の数を超えたら先頭の色に戻る。
    pub(crate) fn diagram_box(&self, index: usize) -> TextStyle {
        // 本文の色も使い回すが、図の線 (blue) と矢じり (mauve) の色は除き、
        // 続けて割り当たる箱どうしの色相が離れる順に並べる。
        let colors = [
            self.green,
            self.pink,
            self.gold,
            self.sky,
            self.rose,
            self.lavender,
            self.teal,
        ];
        colored(colors[index % colors.len()])
    }

    pub(crate) fn diagram_arrow(&self) -> TextStyle {
        colored(self.mauve)
    }

    pub(crate) fn error(&self) -> TextStyle {
        colored_bold(self.rose)
    }

    /// 検索マッチ。地を明るく塗って本文から切り離す。前景を INK_DARK に固定
    /// するのは、元の span の色 (見出しの gold、コードの green) を残すと塗った
    /// 地とのコントラストが足りず、塗った範囲ほど読みにくくなるため。
    pub(crate) fn search(&self) -> TextStyle {
        TextStyle {
            fg: Some(INK_DARK),
            bg: Some(self.search_match),
            bold: true,
            ..TextStyle::default()
        }
    }

    /// `n`/`N` でいま指しているマッチ。他のマッチと同じ形のまま色相だけ変え、
    /// 画面に複数のマッチが出ていてもどれを指しているかが分かるようにする。
    pub(crate) fn search_current(&self) -> TextStyle {
        TextStyle {
            bg: Some(self.search_current),
            ..self.search()
        }
    }
}

fn colored(fg: Color) -> TextStyle {
    TextStyle {
        fg: Some(fg),
        ..TextStyle::default()
    }
}

fn colored_bold(fg: Color) -> TextStyle {
    TextStyle {
        bold: true,
        ..colored(fg)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct TextStyle {
    pub(crate) fg: Option<Color>,
    pub(crate) bg: Option<Color>,
    pub(crate) bold: bool,
    pub(crate) dim: bool,
    pub(crate) underlined: bool,
    pub(crate) reverse: bool,
}

impl TextStyle {
    pub(crate) fn normal() -> Self {
        Self::default()
    }

    /// Mermaid の明るい fill に載せるラベル。書き手が文字色を指定していない
    /// 場合に使う。
    pub(crate) fn on_light_fill(fill: Color) -> Self {
        Self {
            fg: Some(INK_DARK),
            bg: Some(fill),
            ..Self::default()
        }
    }

    /// Mermaid の暗い fill に載せるラベル。書き手が文字色を指定していない
    /// 場合に使う。
    pub(crate) fn on_dark_fill(fill: Color) -> Self {
        Self {
            fg: Some(INK_LIGHT),
            bg: Some(fill),
            ..Self::default()
        }
    }

    /// chrome (ステータス行・ヘルプパネル) の文字。本文のスタイルと違い、
    /// 色は呼び出し側が状態に応じて選ぶ。
    pub(crate) fn chrome(fg: Color) -> Self {
        colored(fg)
    }

    /// chrome の主役となる文字。ステータス行ではファイル名だけに使い、
    /// 状態バッジは色だけで区別させて重みを一段落とす。
    pub(crate) fn chrome_strong(fg: Color) -> Self {
        colored_bold(fg)
    }

    pub(crate) fn syntect(fg: syntect::highlighting::Color) -> Self {
        Self {
            fg: Some(Color::Rgb {
                r: fg.r,
                g: fg.g,
                b: fg.b,
            }),
            ..Self::default()
        }
    }

    pub(crate) fn attributes(self) -> impl Iterator<Item = Attribute> {
        [
            self.bold.then_some(Attribute::Bold),
            self.dim.then_some(Attribute::Dim),
            self.underlined.then_some(Attribute::Underlined),
            self.reverse.then_some(Attribute::Reverse),
        ]
        .into_iter()
        .flatten()
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StyledSpan {
    pub(crate) text: String,
    pub(crate) style: TextStyle,
}

impl StyledSpan {
    pub(crate) fn new(text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            text: text.into(),
            style,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct StyledLine {
    pub(crate) spans: Vec<StyledSpan>,
}

impl StyledLine {
    pub(crate) fn empty() -> Self {
        Self { spans: Vec::new() }
    }

    pub(crate) fn styled(text: impl Into<String>, style: TextStyle) -> Self {
        Self {
            spans: vec![StyledSpan::new(text, style)],
        }
    }

    pub(crate) fn push(&mut self, text: impl AsRef<str> + Into<String>, style: TextStyle) {
        if text.as_ref().is_empty() {
            return;
        }
        if let Some(last) = self.spans.last_mut()
            && last.style == style
        {
            last.text.push_str(text.as_ref());
            return;
        }
        self.spans.push(StyledSpan::new(text, style));
    }

    pub(crate) fn width(&self) -> usize {
        self.spans
            .iter()
            .map(|span| display_width(&span.text))
            .sum()
    }

    pub(crate) fn plain_text(&self) -> String {
        self.spans.iter().map(|span| span.text.as_str()).collect()
    }
}

pub(crate) fn wrap_line(line: StyledLine, width: usize) -> impl Iterator<Item = StyledLine> {
    let width = width.max(1);
    let mut wrapped = Vec::new();
    let mut current = StyledLine::empty();
    let mut column = 0;
    if line.width() <= width {
        current = line;
    } else {
        for span in line.spans {
            let mut start = 0;
            for (i, ch) in span.text.char_indices() {
                let size = char_width(ch);
                if column > 0 && column + size > width {
                    current.push(&span.text[start..i], span.style);
                    wrapped.push(current);
                    current = StyledLine::empty();
                    start = i;
                    column = 0;
                }
                column += size;
            }
            current.push(&span.text[start..], span.style);
        }
    }
    wrapped.into_iter().chain(std::iter::once(current))
}

pub(crate) fn slice_line(line: &StyledLine, left: usize, width: usize) -> StyledLine {
    if width == 0 {
        return StyledLine::empty();
    }
    let right = left.saturating_add(width);
    let mut output = StyledLine::empty();
    let mut column = 0;
    for span in &line.spans {
        if column >= right {
            break;
        }
        if span.text.is_ascii() {
            let start = left.saturating_sub(column);
            let end = (right - column).min(span.text.len());
            if start < end {
                output.push(&span.text[start..end], span.style);
            }
            column += span.text.len();
            continue;
        }
        let mut start = 0;
        for (i, ch) in span.text.char_indices() {
            let next = column + char_width(ch);
            if column < left {
                start = i + ch.len_utf8();
                if next > left {
                    output.push(" ".repeat(next - left), span.style);
                }
            } else if next > right {
                output.push(&span.text[start..i], span.style);
                return output;
            }
            column = next;
        }
        output.push(&span.text[start..], span.style);
    }
    output
}

pub(crate) fn char_width(ch: char) -> usize {
    UnicodeWidthChar::width(ch).unwrap_or(0).max(1)
}

pub(crate) fn display_width(text: &str) -> usize {
    if text.is_ascii() {
        text.len()
    } else {
        text.chars().map(char_width).sum()
    }
}

/// `query` に一致する範囲を塗り直した行を返す。`current` は、その行が `n`/`N`
/// でいま指しているマッチかどうか。マッチ部分は元の span のスタイルを捨てるの
/// で、地色を敷いた行 (sticky の帯、diff の変更行) に重ねてもマッチだけが
/// ハイライトの色で残る。
pub(crate) fn line_with_search_highlight(
    line: &StyledLine,
    query: &str,
    current: bool,
    scheme: &Scheme,
) -> StyledLine {
    if query.is_empty() {
        return line.clone();
    }

    let style = if current {
        scheme.search_current()
    } else {
        scheme.search()
    };
    let plain = line.plain_text();
    let ranges = find_match_ranges(&plain, query);
    line_with_style_overlay(line, &ranges, |_| style)
}

/// 全 span の背景を `bg` に置き換える。前景色と属性は保つ。ただし自前の背景を
/// 持つ span (Mermaid の fill) は、前景色がその背景に合わせて選ばれているので、
/// 背景と一緒に捨てて既定色へ戻す。
pub(crate) fn line_with_bg(line: &StyledLine, bg: Color) -> StyledLine {
    StyledLine {
        spans: line
            .spans
            .iter()
            .map(|span| {
                let fg = if span.style.bg.is_some() {
                    None
                } else {
                    span.style.fg
                };
                StyledSpan::new(
                    span.text.clone(),
                    TextStyle {
                        fg,
                        bg: Some(bg),
                        ..span.style
                    },
                )
            })
            .collect(),
    }
}

/// plain text への byte range にある部分だけ背景を `bg` に置き換える。
/// 前景色と属性は元の span を保つ。
pub(crate) fn line_with_bg_ranges(
    line: &StyledLine,
    ranges: &[std::ops::Range<usize>],
    bg: Color,
) -> StyledLine {
    line_with_style_overlay(line, ranges, |style| TextStyle {
        bg: Some(bg),
        ..style
    })
}

/// plain text への byte range と重なる部分のスタイルを `overlay` の返り値へ
/// 差し替える。range が span 内の char 境界に合わない場合、その span では
/// 差し替えず元のスタイルを残す。
fn line_with_style_overlay(
    line: &StyledLine,
    ranges: &[std::ops::Range<usize>],
    overlay: impl Fn(TextStyle) -> TextStyle,
) -> StyledLine {
    if ranges.is_empty() {
        return line.clone();
    }

    let mut output = StyledLine::empty();
    let mut offset = 0usize;
    let mut remaining = ranges;

    for span in &line.spans {
        let span_start = offset;
        let span_end = span_start + span.text.len();
        let mut cursor = 0usize;

        while remaining
            .first()
            .is_some_and(|range| range.end <= span_start)
        {
            remaining = &remaining[1..];
        }
        for range in remaining.iter().take_while(|range| range.start < span_end) {
            let start = range.start.saturating_sub(span_start).min(span.text.len());
            let end = range.end.saturating_sub(span_start).min(span.text.len());
            if !span.text.is_char_boundary(start) || !span.text.is_char_boundary(end) {
                continue;
            }

            if cursor < start {
                output.push(&span.text[cursor..start], span.style);
            }
            if start < end {
                output.push(&span.text[start..end], overlay(span.style));
            }
            cursor = end;
        }

        if cursor < span.text.len() {
            output.push(&span.text[cursor..], span.style);
        }

        offset = span_end;
    }

    output
}

fn find_match_ranges(text: &str, query: &str) -> Vec<std::ops::Range<usize>> {
    let haystack = text.to_lowercase();
    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }

    let mut ranges = Vec::new();
    let mut start = 0usize;

    while let Some(found) = haystack[start..].find(&needle) {
        let absolute = start + found;
        let end = absolute + needle.len();
        ranges.push(absolute..end);
        start = end;
    }

    ranges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sliced_spans_match_individual_display_cells() {
        let mut line = StyledLine::styled("aあb", Scheme::DARK.code());
        line.push("abc", Scheme::DARK.marker());
        line.push("いc🎵", TextStyle::normal());
        for left in 0..=line.width() + 1 {
            for width in 0..=line.width() + 1 {
                let mut expected = StyledLine::empty();
                let mut column = 0;
                for span in &line.spans {
                    for ch in span.text.chars() {
                        let end = column + char_width(ch);
                        if width > 0 && column < left && left < end {
                            expected.push(" ", span.style);
                        } else if column >= left && end <= left + width {
                            expected.push(ch.to_string(), span.style);
                        }
                        column = end;
                    }
                }
                assert_eq!(slice_line(&line, left, width), expected);
            }
        }
    }

    #[test]
    fn wrapping_preserves_styles_and_wide_characters() {
        let mut line = StyledLine::styled("abcdあ", Scheme::DARK.code());
        line.push("い12", Scheme::DARK.marker());
        for width in 0..=line.width() + 1 {
            let mut restored = StyledLine::empty();
            for row in wrap_line(line.clone(), width) {
                assert!(row.width() <= width.max(1) || row.plain_text().chars().count() == 1);
                for span in row.spans {
                    restored.push(span.text, span.style);
                }
            }
            assert_eq!(restored, line);
        }
    }

    #[test]
    fn wide_char_cut_by_the_left_edge_leaves_a_blank() {
        let line = StyledLine::styled("あいう", TextStyle::normal());

        assert_eq!(slice_line(&line, 1, 4).plain_text(), " い");
    }

    #[test]
    fn slices_line_by_display_columns() {
        let line = StyledLine::styled("abcdef", TextStyle::normal());

        assert_eq!(slice_line(&line, 2, 3).plain_text(), "cde");
    }

    #[test]
    fn bg_overlay_keeps_fg_and_splits_spans() {
        let line = StyledLine::styled("hello world", Scheme::DARK.code());

        let output = line_with_bg_ranges(&line, std::slice::from_ref(&(6..11)), Color::Red);

        assert_eq!(output.plain_text(), "hello world");
        assert_eq!(output.spans.len(), 2);
        assert_eq!(output.spans[0].style.bg, None);
        assert_eq!(output.spans[1].text, "world");
        assert_eq!(output.spans[1].style.bg, Some(Color::Red));
        assert_eq!(output.spans[1].style.fg, Scheme::DARK.code().fg);
    }

    #[test]
    fn line_bg_drops_a_foreground_picked_for_the_replaced_background() {
        let line = StyledLine::styled("label", TextStyle::on_light_fill(Color::Yellow));

        let output = line_with_bg(&line, Color::Blue);

        assert_eq!(output.spans[0].style.bg, Some(Color::Blue));
        assert_eq!(output.spans[0].style.fg, None);
    }

    #[test]
    fn line_bg_replaces_every_span_background() {
        let mut line = StyledLine::styled("a", Scheme::DARK.code());
        line.push("b", Scheme::DARK.heading(1));

        let output = line_with_bg(&line, Color::Blue);

        assert!(
            output
                .spans
                .iter()
                .all(|span| span.style.bg == Some(Color::Blue))
        );
        assert_eq!(output.spans[1].style.fg, Scheme::DARK.heading(1).fg);
        assert!(output.spans[1].style.bold);
    }
}
