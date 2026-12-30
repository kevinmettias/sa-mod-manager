//! Answering whoever calls, each on a thread of its own.

use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use super::home_network::is_at_home;
use super::page::{Answer, Shown};
use super::request::{Arrived, read};

/// A phone needs two or three lines at a time. Nobody at home has more phones than this
/// is enough for.
const MOST_LINES: usize = 24;

/// A line on which nothing is asked for so long is given up.
const QUIET: Duration = Duration::from_secs(20);

/// A request that is not whole after this time is none.
const WHOLE_WITHIN: Duration = Duration::from_secs(5);

/// How long the phone may take for a part of an answer.
const TAKEN_WITHIN: Duration = Duration::from_secs(20);

/// The pause after the door could not be opened for somebody.
const PAUSE: Duration = Duration::from_millis(100);

/// The page takes nothing from anywhere else, and nobody else can show it as a part of theirs.
const RULES: &str = "Content-Security-Policy: default-src 'none'; script-src 'self'; style-src 'self'; img-src 'self'; \
connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'\r\n\
X-Content-Type-Options: nosniff\r\nReferrer-Policy: no-referrer\r\n";

/// Wait for phones until it is over.
pub(crate) fn answer_all(listener: &TcpListener, shown: &Arc<Shown>)
{
    while !shown.is_over.load(Ordering::SeqCst)
    {
        let Ok((line, caller)) = listener.accept() else
        {
            std::thread::sleep(PAUSE);
            continue;
        };
        let is_free = shown.lines.load(Ordering::SeqCst) < MOST_LINES;
        if shown.is_over.load(Ordering::SeqCst) || !is_at_home(caller) || !is_free
        {
            continue;
        }
        shown.lines.fetch_add(1, Ordering::SeqCst);
        let shared = Arc::clone(shown);
        let begun = std::thread::Builder::new().name("phone-map-line".to_string()).spawn(move || {
            // A phone that goes away in the middle of an answer is nothing to report.
            drop(answer_line(line, &shared));
            shared.lines.fetch_sub(1, Ordering::SeqCst);
        });
        if begun.is_err()
        {
            shown.lines.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// Answer one request after the other until the phone hangs up.
fn answer_line(mut line: TcpStream, shown: &Shown) -> io::Result<()>
{
    line.set_nodelay(true)?;
    line.set_write_timeout(Some(TAKEN_WITHIN))?;
    let mut waiting = Vec::new();
    let mut begun = None;
    loop
    {
        match read(&waiting)
        {
            Arrived::Nonsense => return Ok(()),
            Arrived::Whole(request, length) =>
            {
                waiting.drain(..length);
                begun = None;
                if shown.is_over.load(Ordering::SeqCst)
                {
                    return Ok(());
                }
                send(&mut line, &shown.answer(&request), request.is_last)?;
                if request.is_last
                {
                    return Ok(());
                }
            }
            Arrived::Part =>
            {
                let within = if waiting.is_empty() { QUIET } else { WHOLE_WITHIN };
                let since = *begun.get_or_insert_with(Instant::now);
                let left = within.saturating_sub(since.elapsed());
                if left.is_zero() || shown.is_over.load(Ordering::SeqCst)
                {
                    return Ok(());
                }
                line.set_read_timeout(Some(left))?;
                let mut part = [0_u8; 2048];
                let count = line.read(&mut part)?;
                if count == 0
                {
                    return Ok(());
                }
                if waiting.is_empty()
                {
                    begun = Some(Instant::now());
                }
                waiting.extend_from_slice(part.get(..count).unwrap_or_default());
            }
        }
    }
}

fn send(line: &mut TcpStream, answer: &Answer, is_last: bool) -> io::Result<()>
{
    let kept = if answer.is_kept { "private, max-age=86400, immutable" } else { "no-store" };
    let after = if is_last { "close" } else { "keep-alive" };
    let (status, mime, length) = (answer.status.line(), answer.mime, answer.body.len());
    let head = format!(
        "HTTP/1.1 {status}\r\nContent-Type: {mime}\r\nContent-Length: {length}\r\nCache-Control: {kept}\r\nConnection: {after}\r\n{RULES}\r\n"
    );
    line.write_all(head.as_bytes())?;
    line.write_all(&answer.body)?;
    return line.flush();
}
