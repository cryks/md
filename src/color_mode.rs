//! 端末がダーク背景かライト背景かを問い合わせて、配色を選ぶ。
//!
//! 問い合わせ方は 2 つある。実際の地色を答える OSC 11 を先に試し、OSC 11 を
//! 知らない端末には、配色モードを答える `CSI ? 996 n` を送る。
//!
//! どちらの応答も端末の入力として届く。crossterm がイベントを読み始めた後に
//! 届くとキー入力として読まれるので、問い合わせは pager が端末を掴む前に
//! 済ませる。

use terminal_colorsaurus::{Error, QueryOptions, ThemeMode, theme_mode};

use crate::style::Scheme;

/// 端末の地色に合う配色。どちらの問い合わせにも答えない端末と、端末に
/// つながっていない場合はダーク用にする。
pub(crate) fn terminal_scheme() -> &'static Scheme {
    let mode = match theme_mode(QueryOptions::default()) {
        Ok(mode) => Some(mode),
        Err(Error::UnsupportedTerminal(_)) => reported_mode(),
        Err(_) => None,
    };
    match mode {
        Some(ThemeMode::Light) => &Scheme::LIGHT,
        Some(ThemeMode::Dark) | None => &Scheme::DARK,
    }
}

/// `CSI ? 996 n` に対して端末が答えた配色モード。
#[cfg(unix)]
fn reported_mode() -> Option<ThemeMode> {
    use std::{fs::File, os::unix::fs::OpenOptionsExt};

    use crossterm::terminal::{disable_raw_mode, enable_raw_mode};

    // 答えない端末で read が止まらないよう、ノンブロッキングで開く。
    let mut tty = File::options()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open("/dev/tty")
        .ok()?;
    // raw モードにしないと、応答が画面に echo され、改行が来るまで読めない。
    enable_raw_mode().ok()?;
    let reply = query_mode(&mut tty);
    let _ = disable_raw_mode();

    mode_in_reply(&reply.ok()?)
}

#[cfg(not(unix))]
fn reported_mode() -> Option<ThemeMode> {
    None
}

/// 配色モードの問い合わせを送り、端末の応答を返す。
///
/// 問い合わせの後ろに DA1 (`CSI c`) を続ける。DA1 にはほぼすべての端末が答え、
/// 応答は問い合わせた順に返るので、`c` で終わる DA1 の応答まで読めば、996 を
/// 知らない端末でもそこで読み終えられる。
#[cfg(unix)]
fn query_mode(tty: &mut std::fs::File) -> std::io::Result<Vec<u8>> {
    use std::{
        io::{ErrorKind, Read, Write},
        thread,
        time::{Duration, Instant},
    };

    const REPLY_TIMEOUT: Duration = Duration::from_secs(1);
    const RETRY_INTERVAL: Duration = Duration::from_millis(2);

    tty.write_all(b"\x1b[?996n\x1b[c")?;
    tty.flush()?;

    let deadline = Instant::now() + REPLY_TIMEOUT;
    let mut reply = Vec::new();
    let mut chunk = [0u8; 64];
    while !reply.ends_with(b"c") && Instant::now() < deadline {
        match tty.read(&mut chunk) {
            Ok(read) => reply.extend_from_slice(&chunk[..read]),
            Err(error) if error.kind() == ErrorKind::WouldBlock => thread::sleep(RETRY_INTERVAL),
            Err(error) => return Err(error),
        }
    }
    Ok(reply)
}

/// 端末の応答に含まれる `CSI ? 997 ; 1 n` (ダーク) か `CSI ? 997 ; 2 n` (ライト)。
#[cfg_attr(not(unix), allow(dead_code))]
fn mode_in_reply(reply: &[u8]) -> Option<ThemeMode> {
    const REPORT: &[u8] = b"\x1b[?997;";

    let start = reply
        .windows(REPORT.len())
        .position(|window| window == REPORT)?;
    match reply.get(start + REPORT.len()..)? {
        [b'1', b'n', ..] => Some(ThemeMode::Dark),
        [b'2', b'n', ..] => Some(ThemeMode::Light),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_mode_reported_before_the_da1_reply() {
        assert_eq!(
            mode_in_reply(b"\x1b[?997;1n\x1b[?62;22c"),
            Some(ThemeMode::Dark)
        );
        assert_eq!(
            mode_in_reply(b"\x1b[?997;2n\x1b[?62;22c"),
            Some(ThemeMode::Light)
        );
    }

    #[test]
    fn terminal_that_only_answers_da1_reports_no_mode() {
        assert_eq!(mode_in_reply(b"\x1b[?62;22c"), None);
    }

    #[test]
    fn keys_typed_ahead_of_the_reply_are_skipped() {
        assert_eq!(
            mode_in_reply(b"jj\x1b[?997;2n\x1b[?62;22c"),
            Some(ThemeMode::Light)
        );
    }
}
