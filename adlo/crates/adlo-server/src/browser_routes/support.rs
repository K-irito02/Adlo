use super::*;

#[derive(Debug, serde::Deserialize)]
pub(super) struct RawPortQuery {
    pub(super) port: Option<String>,
}

pub(super) fn invalid_request(message: impl Into<String>) -> ServerError {
    ServerError::new(ErrorCode::InvalidRequest, message)
}

pub(super) fn map_port_details(details: PortDetails) -> BrowserPortDetails {
    BrowserPortDetails {
        port: details.port,
        is_open: details.is_open,
        protocol: details.protocol,
        local_address: details.local_address,
        processes: details
            .processes
            .into_iter()
            .map(|process| BrowserPortProcess {
                pid: process.pid,
                name: process.name,
                command: process.command,
            })
            .collect(),
        process_error: details.process_error,
    }
}

pub(super) fn parse_scan_ports(raw: Option<&str>) -> Result<Vec<u16>, ServerError> {
    let Some(raw) = raw else {
        return Ok(default_browser_configured_ports());
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(invalid_request("port list is empty"));
    }
    let mut ports = Vec::new();
    for token in trimmed.split(',') {
        let token = token.trim();
        let port: u16 = token
            .parse()
            .map_err(|_| invalid_request(format!("invalid port number: {token}")))?;
        ports.push(port);
    }
    validate_scan_ports(&ports).map_err(invalid_request)?;
    Ok(ports)
}

pub(super) fn parse_port_param(raw: Option<&str>) -> Result<u16, ServerError> {
    let raw = raw
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| invalid_request("port is required"))?;
    let port: u32 = raw
        .parse()
        .map_err(|_| invalid_request(format!("invalid port number: {raw}")))?;
    if !(1..=65535).contains(&port) {
        return Err(invalid_request(format!("invalid port number: {raw}")));
    }
    Ok(port as u16)
}

pub(super) async fn browser_move_bookmark(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<adlo_protocol::BrowserBookmarksSnapshot>, ServerError> {
    let request: adlo_protocol::BrowserMoveBookmarkRequest = parse_body(body)?;
    with_browser_data(&state, |store| store.move_bookmark_item(&request))
}

pub(super) async fn browser_script(
    State(state): State<ServerState>,
    body: Result<Json<Value>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<bool>, ServerError> {
    let request: adlo_protocol::BrowserScriptInput = parse_body(body)?;
    ensure_browser(&state);
    Ok(Json(
        state
            .browser
            .evaluate_script(&request)
            .map_err(browser_error)?,
    ))
}
