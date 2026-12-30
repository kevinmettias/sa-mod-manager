//! What a phone asks for: the first line of a request, and whether another one follows.

/// A request with more than this before its empty line is none of the page.
pub(crate) const LONGEST_HEAD: usize = 8 * 1024;

const END_OF_HEAD: &[u8] = b"\r\n\r\n";

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Request
{
    /// Nothing can be changed here, so it is only looked at.
    pub(crate) is_get: bool,
    /// The path without what stands behind a question mark.
    pub(crate) path: String,
    /// The phone does not ask again on this line.
    pub(crate) is_last: bool,
}

/// What has come of a request until now.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Arrived
{
    /// The end is still missing.
    Part,
    /// A whole one, and how many bytes it takes.
    Whole(Request, usize),
    /// This is no request that could be answered.
    Nonsense,
}

pub(crate) fn read(bytes: &[u8]) -> Arrived
{
    let Some(end) = bytes.windows(END_OF_HEAD.len()).position(|part| return part == END_OF_HEAD) else
    {
        return if bytes.len() >= LONGEST_HEAD { Arrived::Nonsense } else { Arrived::Part };
    };
    let head = bytes.get(..end).and_then(|head| return std::str::from_utf8(head).ok());
    let request = head.and_then(whole);
    return match request
    {
        Some(request) => Arrived::Whole(request, end.saturating_add(END_OF_HEAD.len())),
        None => Arrived::Nonsense,
    };
}

fn whole(head: &str) -> Option<Request>
{
    let (first, rest) = head.split_once("\r\n").unwrap_or((head, ""));
    let mut parts = first.split(' ');
    let (method, target, version) = (parts.next()?, parts.next()?, parts.next()?);
    if parts.next().is_some() || !target.starts_with('/')
    {
        return None;
    }
    let mut is_last = match version
    {
        "HTTP/1.1" => false,
        "HTTP/1.0" => true,
        _ => return None,
    };
    for line in rest.split("\r\n").filter(|line| return !line.is_empty())
    {
        let (name, value) = line.split_once(':')?;
        let value = value.trim();
        match name.to_ascii_lowercase().as_str()
        {
            // The page sends nothing. What follows would be taken for the next request.
            "content-length" if value != "0" => return None,
            "transfer-encoding" => return None,
            "connection" if value.eq_ignore_ascii_case("close") => is_last = true,
            _ => {}
        }
    }
    let path = target.split('?').next().unwrap_or_default().to_string();
    return Some(Request { is_get: method == "GET", path, is_last });
}

#[cfg(test)]
mod tests
{
    use super::*;

    fn asked(text: &str) -> Arrived
    {
        return read(text.as_bytes());
    }

    #[test]
    fn a_request_is_read_once_all_of_it_is_there()
    {
        let text = "GET /key/now.json?3 HTTP/1.1\r\nHost: 192.168.1.2:8430\r\n\r\n";
        let request = Request { is_get: true, path: "/key/now.json".to_string(), is_last: false };
        assert_eq!(asked(text), Arrived::Whole(request, text.len()));
        assert_eq!(asked(text.trim_end()), Arrived::Part);
        assert_eq!(asked(""), Arrived::Part);
    }

    #[test]
    fn whoever_wants_to_end_the_line_can()
    {
        let is_last = |text: &str| return matches!(asked(text), Arrived::Whole(request, _) if request.is_last);
        assert!(is_last("GET / HTTP/1.0\r\n\r\n"));
        assert!(is_last("GET / HTTP/1.1\r\nConnection: Close\r\n\r\n"));
        assert!(!is_last("GET / HTTP/1.1\r\nConnection: keep-alive\r\n\r\n"));
    }

    #[test]
    fn what_brings_something_along_or_is_no_request_is_refused()
    {
        for text in [
            "POST / HTTP/1.1\r\nContent-Length: 4\r\n\r\nabcd",
            "POST / HTTP/1.1\r\nTransfer-Encoding: chunked\r\n\r\n",
            "GET http://other/ HTTP/1.1\r\n\r\n",
            "GET / HTTP/2\r\n\r\n",
            "GET /a b HTTP/1.1\r\n\r\n",
            "\u{1}\u{2}\r\n\r\n",
        ]
        {
            assert_eq!(asked(text), Arrived::Nonsense, "{text:?}");
        }
        assert_eq!(read(&[0xFF; LONGEST_HEAD]), Arrived::Nonsense);
        assert!(matches!(asked("POST / HTTP/1.1\r\n\r\n"), Arrived::Whole(request, _) if !request.is_get));
    }
}
