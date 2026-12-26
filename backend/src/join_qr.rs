//! The address a phone opens to join a campaign, and that address drawn as a QR code.
//!
//! APIs:
//! - `join_address`: the address that carries a campaign's join code
//! - `join_qr_svg`: an address drawn as a QR code in SVG

use qrcode::render::svg;
use qrcode::types::QrError;
use qrcode::QrCode;

/// Description: The colour of the code's dark squares, the ink of Style A.
const INK: &str = "#0b0b0c";

/// Description: The colour of the code's light squares and its quiet zone, the paper of Style A.
const PAPER: &str = "#e8e2d4";

/// Description: The smallest width and height of the drawn code, in SVG units.
const MIN_SIDE: u32 = 480;

/// Description: Makes the address a phone opens to join a campaign. It is the address the
/// Keeper's menu bar shows, with the join code added.
/// Inputs:
/// - `lan`: this computer's address on the local network, or `None` when it has none.
/// - `host`: the `Host` header of the Keeper's request, which gives the port, and gives the
///   name when `lan` is `None`.
/// - `code`: the campaign's join code.
/// Outputs: the address, as `http://name:port/play?code=CODE`.
/// Constraints: the code is not escaped, so it must be letters and digits only.
pub fn join_address(lan: Option<&str>, host: &str, code: &str) -> String {
    let (name, port) = split_host(host);
    let name = lan.unwrap_or(name);
    format!("http://{name}{port}/play?code={code}")
}

/// Description: Draws an address as a QR code, ink on paper, with a quiet zone around it.
/// Inputs:
/// - `address`: the text the code holds.
/// Outputs: the SVG document, or an error when the text is too long for a QR code.
pub fn join_qr_svg(address: &str) -> Result<String, QrError> {
    let code = QrCode::new(address.as_bytes())?;
    Ok(code
        .render::<svg::Color>()
        .min_dimensions(MIN_SIDE, MIN_SIDE)
        .dark_color(svg::Color(INK))
        .light_color(svg::Color(PAPER))
        .quiet_zone(true)
        .build())
}

/// Description: Splits a `Host` header into its name and its port.
/// Inputs:
/// - `host`: a name or an address, with or without a port.
/// Outputs: the name, and the port with its colon, or an empty string when there is none.
fn split_host(host: &str) -> (&str, &str) {
    match host.rfind(':') {
        Some(at) if !host[at..].contains(']') => host.split_at(at),
        _ => (host, ""),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Description: Checks that the address takes the local network name, the request's port
    /// and the join code.
    /// Inputs: none.
    /// Outputs: none.
    #[test]
    fn the_address_carries_the_join_code() {
        assert_eq!(
            join_address(Some("192.168.1.20"), "localhost:8080", "K7WQ3M"),
            "http://192.168.1.20:8080/play?code=K7WQ3M"
        );
    }

    /// Description: Checks that without a local network address the request's own name is kept,
    /// with a port, without one, and for a bracketed IPv6 address.
    /// Inputs: none.
    /// Outputs: none.
    #[test]
    fn the_address_falls_back_to_the_request_host() {
        assert_eq!(join_address(None, "127.0.0.1:8095", "K7WQ3M"), "http://127.0.0.1:8095/play?code=K7WQ3M");
        assert_eq!(join_address(None, "table.test", "K7WQ3M"), "http://table.test/play?code=K7WQ3M");
        assert_eq!(join_address(None, "[::1]", "K7WQ3M"), "http://[::1]/play?code=K7WQ3M");
    }

    /// Description: Checks that a normal join address is drawn as an SVG in the two colours.
    /// Inputs: none.
    /// Outputs: none.
    #[test]
    fn a_join_address_is_drawn_as_svg_in_ink_on_paper() {
        let picture = join_qr_svg("http://192.168.1.20:8080/play?code=K7WQ3M").unwrap();
        assert!(picture.contains("<svg"));
        assert!(picture.contains("viewBox"));
        assert!(picture.contains(INK));
        assert!(picture.contains(PAPER));
    }
}
