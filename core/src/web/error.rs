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

/// Whether a failure need not be said again: the engine retries a page it could not reach by
/// itself (after about 1 and 5 seconds, tried live 2026-12-08), and each retry ends as "connection
/// aborted" (`Broken`) at the same address. Such an end right after a failure said for that address
/// (`last`, until a page loads) is not said again; any other failure is (Refresh says it again).
pub fn said_already(last: Option<&str>, address: &str, failure: Failure) -> bool {
    failure == Failure::Broken && last == Some(address)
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
    format!("Internet Explorer cannot open the Internet site {address}.\n\n{reason}")
}

/// 2000's page for `failure` (its title becomes the window's: "Cannot find server - Microsoft
/// Internet Explorer", as captured).
pub fn page(failure: Failure) -> String {
    let (title, last) = match failure {
        Failure::Certificate => ("Cannot find server", "The security certificate was not accepted"),
        _ => ("Cannot find server", "Cannot find server or DNS Error"),
    };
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

/// The script that puts `html` in the place of the empty page the engine shows for a failure (the
/// page's address stays the one tried; no new step in the history).
pub fn page_script(html: &str) -> String {
    format!("document.open();document.write({});document.close();", js_string(html))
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

    #[test]
    fn the_engines_own_retries_are_not_said_again() {
        let a = "http://example.invalid/";
        assert!(said_already(Some(a), a, Failure::Broken));
        assert!(!said_already(Some(a), a, Failure::NameNotResolved), "Refresh says it again");
        assert!(!said_already(Some("http://other.invalid/"), a, Failure::Broken));
        assert!(!said_already(None, a, Failure::Broken), "a first failure is said");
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
        let s = page_script(&page(Failure::Broken));
        assert!(s.starts_with("document.open();document.write(\"") && s.ends_with("\");document.close();"));
        assert!(!s.contains('<') && !s.contains('\n'));
    }
}
