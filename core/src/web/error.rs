//! A page that could not be reached, as each look's Internet Explorer said it (decisions.md,
//! "Internet Explorer: a plain word is a search, a failed page the old browser's own"): the
//! engine's own modern error page is switched off, and the failure it reports
//! (`ICoreWebView2NavigationCompletedEventArgs::WebErrorStatus`) is shown the old way.
//!
//! - **98's Internet Explorer 4.01** (also under 95): its message box "Internet Explorer cannot open
//!   the Internet site <address>." with the reason below (the Reference PC's
//!   `win98-truecolor-ie-error-unreachable`: IE 4 had no error page; the page view stays empty).
//! - **2000's Internet Explorer 5.01** (also under XP and 7): its page "The page cannot be displayed"
//!   (`win2000-truecolor-ie-error-page-cannot-be-displayed`: the heading, the first paragraph, the
//!   rule, "Please try the following:" and the first three points as captured; the rest of the list
//!   and the last lines were below the capture's edge, written from IE 5's page as remembered:
//!   PROVISIONAL), written into the empty page the engine leaves (`page_script`), so the address bar
//!   keeps the address tried, Back goes back and Refresh tries again.

use crate::theme::Era;

/// What went wrong, in the old browser's terms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    /// The name was not found (no such site, or no network to ask).
    NameNotResolved,
    /// The server could not be reached or refused (unreachable, refused, disconnected).
    CannotConnect,
    TimedOut,
    /// The connection broke off (reset, aborted, an answer that was not one).
    Broken,
    /// The site's certificate was refused.
    Certificate,
}

/// The failure WebView2's `COREWEBVIEW2_WEB_ERROR_STATUS` names, or None when no error is to be
/// shown: 0 unknown (an HTTP error page, a download), 14 cancelled (Stop, a new address before the
/// page came), 16 an unexpected error, 17 and 18 a sign-in asked for (the engine asks itself).
pub fn failure_of(status: i32) -> Option<Failure> {
    Some(match status {
        // CERTIFICATE_COMMON_NAME_IS_INCORRECT, _EXPIRED, CLIENT_CERTIFICATE_CONTAINS_ERRORS,
        // CERTIFICATE_REVOKED, CERTIFICATE_IS_INVALID
        1..=5 => Failure::Certificate,
        // SERVER_UNREACHABLE, CANNOT_CONNECT, DISCONNECTED
        6 | 11 | 12 => Failure::CannotConnect,
        7 => Failure::TimedOut,
        // ERROR_HTTP_INVALID_SERVER_RESPONSE, CONNECTION_ABORTED, CONNECTION_RESET, REDIRECT_FAILED
        8 | 9 | 10 | 15 => Failure::Broken,
        13 => Failure::NameNotResolved,
        _ => return None,
    })
}

/// A navigation that ended without success, as the window knows it (the review of 2026-12-08, B1
/// and B4).
#[derive(Clone, Copy, Debug)]
pub struct FailedEnd<'a> {
    /// The look shows a failure as a page (2000, XP, 7), else as a message box (95, 98).
    pub page: bool,
    /// The engine's WebErrorStatus.
    pub status: i32,
    /// The navigation that ended is the latest one the engine started (not one a newer navigation,
    /// Stop or a download replaced).
    pub latest: bool,
    /// The address it went to (the last of its redirects), when its start was seen.
    pub tried: Option<&'a str>,
    /// The address the page view reports now.
    pub shown: Option<&'a str>,
    /// The address whose failure was last said (until a page loads).
    pub said_for: Option<&'a str>,
    /// The person asked for a page since then (Enter, Go, Refresh, Back, Forward, Open).
    pub asked: bool,
}

/// What a failed end shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Nothing: the old page is still there (a download, an answer with no content, Stop, a
    /// navigation replaced by a newer one), or no failure to show.
    Nothing,
    /// 2000's page, said (logged) as a new failure.
    Page(Failure),
    /// 2000's page written again over the engine's empty document after its own retry, not said
    /// again.
    PageAgain(Failure),
    /// 98's message box.
    Box(Failure),
}

impl Shown {
    pub fn failure(self) -> Option<Failure> {
        match self {
            Shown::Nothing => None,
            Shown::Page(f) | Shown::PageAgain(f) | Shown::Box(f) => Some(f),
        }
    }
    /// A failure said anew (it is remembered, and the person's asking starts over).
    pub fn is_new(self) -> bool {
        matches!(self, Shown::Page(_) | Shown::Box(_))
    }
    /// For the log.
    pub fn words(self) -> &'static str {
        match self {
            Shown::Nothing => "nothing shown",
            Shown::Page(_) => "the error page (written)",
            Shown::PageAgain(_) => "the engine's own retry failed again: the page written again, nothing more said",
            Shown::Box(_) => "the message box",
        }
    }
}

/// The rule (the review of 2026-12-08, B1 and B4): something is shown ONLY when the main frame really
/// shows no page for the address tried: the failure is one to show (`failure_of`), the navigation is
/// the latest one, and the page view's address is the address it tried (the engine's empty document
/// for the failure). A download, an answer with no content, Stop or a newer navigation leave the old
/// page and its address: nothing. The same address failing again by itself (the engine's own
/// retries: no new asking by the person) is not said again: 98's box shows at most once, 2000's page
/// is written again silently so the retry's empty document never stays.
pub fn after_failed_end(end: FailedEnd) -> Shown {
    let Some(failure) = failure_of(end.status) else { return Shown::Nothing };
    let Some(tried) = end.tried else { return Shown::Nothing };
    if !end.latest || end.shown != Some(tried) {
        return Shown::Nothing;
    }
    let again = end.said_for == Some(tried) && !end.asked;
    match (end.page, again) {
        (true, false) => Shown::Page(failure),
        (true, true) => Shown::PageAgain(failure),
        (false, false) => Shown::Box(failure),
        (false, true) => Shown::Nothing,
    }
}

/// How `era`'s browser shows a failure: 98's (and 95's) a message box, 2000's a page.
pub fn shown_as_page(era: Era) -> bool {
    !matches!(era, Era::Win95 | Era::Win98)
}

/// The window title of 98's message box.
pub const MESSAGE_TITLE: &str = "Microsoft Internet Explorer";

/// 98's message box: its text for `failure` at `address` (the address as the engine reports it).
/// The first line as captured; the reasons are WinInet's own words for its errors (the capture had
/// "An internal error occurred in the Windows Internet extensions", the PC having no network at all):
/// PROVISIONAL for those not captured.
pub fn message(failure: Failure, address: &str) -> String {
    let reason = match failure {
        Failure::NameNotResolved => "The server name or address could not be resolved",
        Failure::CannotConnect => "A connection with the server could not be established",
        Failure::TimedOut => "The operation timed out",
        Failure::Broken => "The connection with the server was reset",
        Failure::Certificate => "The certificate authority is invalid or incorrect",
    };
    format!("Internet Explorer cannot open the Internet site {}.\n\n{reason}", shortened(address))
}

/// The longest address 98's box shows whole (characters); a longer one shows its start and its end
/// with "..." between (the review of 2026-12-08, B8: a very long address made a box wider than the
/// screen).
pub const BOX_ADDRESS_MOST: usize = 100;

/// `address` as the box shows it: whole up to `BOX_ADDRESS_MOST` characters, else its first 60 and
/// last 37 with "..." between.
pub fn shortened(address: &str) -> String {
    let chars: Vec<char> = address.chars().collect();
    if chars.len() <= BOX_ADDRESS_MOST {
        return address.to_string();
    }
    let head: String = chars[..60].iter().collect();
    let tail: String = chars[chars.len() - 37..].iter().collect();
    format!("{head}...{tail}")
}

/// 2000's page for `failure` (its title becomes the window's: "Cannot find server - Microsoft
/// Internet Explorer", as captured). A certificate refused says so plainly instead (the review of
/// 2026-12-08, B5; PROVISIONAL words, IE 5's own page for it was not captured), still with no way to
/// go on to the site.
pub fn page(failure: Failure) -> String {
    if failure == Failure::Certificate {
        return certificate_page();
    }
    let (title, last) = ("Cannot find server", "Cannot find server or DNS Error");
    // IE 5's own page: Verdana 13pt over 8pt, a table 400 pixels wide, a grey rule. The page
    // picture beside the heading is drawn here (a white page with a blue "i"), PROVISIONAL until it
    // is cut from the Reference PC.
    format!(
        concat!(
            "<html><head><title>{title}</title><style>",
            "body{{margin:15px 13px;background:#fff;color:#000}}",
            "td,p,li{{font:8pt/11pt Verdana,Tahoma,sans-serif;color:#000}}",
            "h1{{font:13pt/15pt Verdana,Tahoma,sans-serif;color:#000;margin:0}}",
            "h2{{font:8pt/11pt Verdana,Tahoma,sans-serif;color:#000;margin:0}}",
            "a:link,a:visited{{font:8pt/11pt Verdana,Tahoma,sans-serif;color:#f00}}",
            "hr{{border:0;border-top:2px solid #c0c0c0;margin:14px 0}}",
            ".pic{{width:23px;height:31px;border:1px solid #000;background:#fff;text-align:center;",
            "font:bold 16px/31px 'Times New Roman',serif;color:#00f}}",
            "</style></head><body>",
            "<table width=\"400\" cellpadding=\"3\" cellspacing=\"5\">",
            "<tr><td valign=\"top\" align=\"left\" width=\"25\"><div class=\"pic\">i</div></td>",
            "<td valign=\"middle\" align=\"left\" width=\"360\"><h1>The page cannot be displayed</h1></td></tr>",
            "<tr><td colspan=\"2\">The page you are looking for is currently unavailable. The Web site might be ",
            "experiencing technical difficulties, or you may need to adjust your browser settings.</td></tr>",
            "<tr><td colspan=\"2\"><hr><p>Please try the following:</p><ul>",
            "<li>Click the <a href=\"javascript:location.reload()\">Refresh</a> button, or try again later.<br><br></li>",
            "<li>If you typed the page address in the Address bar, make sure that it is spelled correctly.<br><br></li>",
            "<li>To check your connection settings, click the <b>Tools</b> menu, and then click <b>Internet Options</b>. ",
            "On the <b>Connections</b> tab, click <b>Settings</b>. The settings should match those provided by your ",
            "local area network (LAN) administrator or Internet service provider (ISP).<br><br></li>",
            "<li>Click the <a href=\"javascript:history.back(1)\">Back</a> button to try another link.</li>",
            "</ul><h2>{last}<br>Internet Explorer</h2></td></tr></table></body></html>"
        ),
        title = title,
        last = last
    )
}

/// The style IE 5's error pages share.
const PAGE_STYLE: &str = concat!(
    "body{margin:15px 13px;background:#fff;color:#000}",
    "td,p,li{font:8pt/11pt Verdana,Tahoma,sans-serif;color:#000}",
    "h1{font:13pt/15pt Verdana,Tahoma,sans-serif;color:#000;margin:0}",
    "h2{font:8pt/11pt Verdana,Tahoma,sans-serif;color:#000;margin:0}",
    "a:link,a:visited{font:8pt/11pt Verdana,Tahoma,sans-serif;color:#f00}",
    "hr{border:0;border-top:2px solid #c0c0c0;margin:14px 0}",
    ".pic{width:23px;height:31px;border:1px solid #000;background:#fff;text-align:center;",
    "font:bold 16px/31px 'Times New Roman',serif;color:#00f}"
);

/// 2000's page for a site whose security certificate was refused (B5; PROVISIONAL words): it says
/// that the certificate was not accepted and the page was not opened; no link goes on to the site.
pub fn certificate_page() -> String {
    format!(
        concat!(
            "<html><head><title>Certificate not accepted</title><style>{style}</style></head><body>",
            "<table width=\"400\" cellpadding=\"3\" cellspacing=\"5\">",
            "<tr><td valign=\"top\" align=\"left\" width=\"25\"><div class=\"pic\">i</div></td>",
            "<td valign=\"middle\" align=\"left\" width=\"360\"><h1>The site's security certificate was not accepted</h1></td></tr>",
            "<tr><td colspan=\"2\">The page was not opened. The Web site's security certificate is not valid for this site, ",
            "has expired, or was not issued by a company you have chosen to trust.</td></tr>",
            "<tr><td colspan=\"2\"><hr><p>Please try the following:</p><ul>",
            "<li>If you typed the page address in the Address bar, make sure that it is spelled correctly.<br><br></li>",
            "<li>Click the <a href=\"javascript:history.back(1)\">Back</a> button to try another link.</li>",
            "</ul><h2>The security certificate was not accepted<br>Internet Explorer</h2></td></tr></table></body></html>"
        ),
        style = PAGE_STYLE
    )
}

/// The script that puts `html` in the place of the empty page the engine shows for the failure of
/// `address` (the page's address stays the one tried; no new step in the history). Guarded (the
/// review of 2026-12-08, B1): it writes only into a document that is the failed address's own or
/// the engine's empty error document (`chrome-error:` or `about:blank`), never into a page the person
/// is on, should a newer page have come in between.
pub fn page_script(html: &str, address: &str) -> String {
    format!(
        "(function(){{var h=location.href;if(h==={}||location.protocol==='chrome-error:'||h==='about:blank'){{document.open();document.write({});document.close();}}}})();",
        js_string(address),
        js_string(html)
    )
}

/// `text` as a JavaScript string literal (double quotes), every character outside plain ASCII and
/// every one that could end the string or a script written as \u escapes.
pub fn js_string(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for unit in text.encode_utf16() {
        match unit {
            0x20..=0x7E if !matches!(unit as u8, b'"' | b'\\' | b'<' | b'>' | b'&' | b'\'') => out.push(unit as u8 as char),
            _ => out.push_str(&format!("\\u{unit:04x}")),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_real_failures_show_an_error() {
        assert_eq!(failure_of(13), Some(Failure::NameNotResolved));
        assert_eq!(failure_of(12), Some(Failure::CannotConnect));
        assert_eq!(failure_of(6), Some(Failure::CannotConnect));
        assert_eq!(failure_of(7), Some(Failure::TimedOut));
        assert_eq!(failure_of(10), Some(Failure::Broken));
        for c in 1..=5 {
            assert_eq!(failure_of(c), Some(Failure::Certificate));
        }
        for none in [0, 14, 16, 17, 18, -1, 99] {
            assert_eq!(failure_of(none), None, "{none}");
        }
    }

    /// The review of 2026-12-08, B1 and B4: shown only when the page view really shows no page for
    /// the address tried; the engine's own retries never pile up boxes, and never leave 2000's page
    /// blank.
    #[test]
    fn a_failure_shows_only_when_no_page_is_there() {
        let a = "http://example.invalid/";
        let old = "https://example.com/form";
        let end = |page: bool, status: i32, latest: bool, tried: Option<&'static str>, shown: Option<&'static str>, said_for: Option<&'static str>, asked: bool| {
            after_failed_end(FailedEnd { page, status, latest, tried, shown, said_for, asked })
        };
        for page in [false, true] {
            let first = if page { Shown::Page(Failure::NameNotResolved) } else { Shown::Box(Failure::NameNotResolved) };
            // A name not found: the engine's empty document at the address tried.
            assert_eq!(end(page, 13, true, Some(a), Some(a), None, true), first);
            // A download (any status) or an answer with no content: the old page is still in view.
            for status in [0, 9, 10, 13, 14] {
                assert_eq!(end(page, status, true, Some("https://example.com/file.zip"), Some(old), None, true), Shown::Nothing, "{status}");
            }
            // A navigation replaced by a newer one, or one whose start was not seen.
            assert_eq!(end(page, 13, false, Some(a), Some(a), None, true), Shown::Nothing);
            assert_eq!(end(page, 13, true, None, Some(a), None, true), Shown::Nothing);
            // Stop, a cancel, a sign-in: no failure to show even at the address.
            for status in [0, 14, 16, 17, 18] {
                assert_eq!(end(page, status, true, Some(a), Some(a), None, true), Shown::Nothing, "{status}");
            }
            // The same address failing again by itself (whatever the status).
            for status in [9, 13, 7] {
                let again = end(page, status, true, Some(a), Some(a), Some(a), false);
                if page {
                    assert!(again.failure().is_some(), "2000: written again");
                    assert!(matches!(again, Shown::PageAgain(_)) && !again.is_new());
                } else {
                    assert_eq!(again, Shown::Nothing, "98: no second box");
                }
            }
            // The person asked again (Refresh, Enter): said again.
            assert!(end(page, 13, true, Some(a), Some(a), Some(a), true).is_new());
            // Another address: said.
            assert!(end(page, 13, true, Some(a), Some(a), Some("http://other.invalid/"), false).is_new());
        }
    }

    #[test]
    fn a_long_address_is_shortened_in_the_box() {
        let short = "http://example.invalid/";
        assert_eq!(shortened(short), short);
        let exact = format!("http://{}", "a".repeat(BOX_ADDRESS_MOST - 7));
        assert_eq!(shortened(&exact), exact);
        let long = format!("http://example.invalid/{}end", "x".repeat(500));
        let s = shortened(&long);
        assert_eq!(s.chars().count(), 100);
        assert!(s.starts_with("http://example.invalid/") && s.contains("...") && s.ends_with("xxend"));
        assert!(message(Failure::TimedOut, &long).contains(&s));
    }

    #[test]
    fn a_refused_certificate_says_so() {
        let p = page(Failure::Certificate);
        assert!(p.contains("<title>Certificate not accepted</title>"));
        assert!(p.contains("security certificate was not accepted") && p.contains("The page was not opened"));
        assert!(!p.contains("Cannot find server"), "not the name error's words");
        assert!(!p.contains("http") && !p.contains("reload"), "no way to go on to the site");
        assert!(page(Failure::NameNotResolved).contains("Cannot find server"));
    }

    #[test]
    fn each_look_says_it_its_own_way() {
        assert!(!shown_as_page(Era::Win95) && !shown_as_page(Era::Win98));
        assert!(shown_as_page(Era::Win2000));
        assert_eq!(
            message(Failure::NameNotResolved, "http://example.invalid/"),
            "Internet Explorer cannot open the Internet site http://example.invalid/.\n\nThe server name or address could not be resolved"
        );
        let page = page(Failure::NameNotResolved);
        assert!(page.contains("<title>Cannot find server</title>"));
        assert!(page.contains("The page cannot be displayed"));
        assert!(page.contains("Please try the following:"));
        assert!(!page.contains("http"), "no address and nothing fetched in the page");
    }

    #[test]
    fn the_page_is_written_as_one_safe_string() {
        assert_eq!(js_string("a\"b\\c"), "\"a\\u0022b\\u005cc\"");
        assert_eq!(js_string("</script>"), "\"\\u003c/script\\u003e\"");
        assert_eq!(js_string("é\n"), "\"\\u00e9\\u000a\"");
        let s = page_script(&page(Failure::Broken), "http://example.invalid/");
        // Written only into the failed address's own document or the engine's empty error document.
        assert!(s.starts_with("(function(){var h=location.href;if(h===\"http://example.invalid/\"||location.protocol==='chrome-error:'||h==='about:blank'){document.open();document.write(\""));
        assert!(s.ends_with("\");document.close();}})();"));
        assert!(!s.contains('<') && !s.contains('\n'));
        assert!(page_script("x", "a\"b").contains("h===\"a\\u0022b\""), "the address as a safe string too");
    }
}
