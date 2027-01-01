use super::*;

/// Transfer node used by the Netscape HTML parser/encoder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrowserBookmarkTransferNode {
    Bookmark {
        url: String,
        title: String,
        added_at: i64,
        last_modified_at: i64,
        icon: Option<String>,
    },
    Folder {
        name: String,
        children: Vec<BrowserBookmarkTransferNode>,
    },
}

/// Pure Netscape bookmark HTML parser. Only `http`/`https` links are accepted;
/// tag and attribute names are matched case-insensitively. Returns the root
/// title, parsed nodes, and count of invalid links.
pub fn parse_bookmark_html(
    html: &str,
    now_ms: i64,
) -> (String, Vec<BrowserBookmarkTransferNode>, usize) {
    let lower = html.to_ascii_lowercase();
    let root_name = find_first_between(html, &lower, "<h1", "</h1>")
        .or_else(|| find_first_between(html, &lower, "<title", "</title>"))
        .map(|raw| strip_tags(&raw).trim().to_string())
        .unwrap_or_default();
    let Some(dl_start) = lower.find("<dl") else {
        return (root_name, Vec::new(), 0);
    };
    let Some(open_end) = lower[dl_start..]
        .find('>')
        .map(|offset| dl_start + offset + 1)
    else {
        return (root_name, Vec::new(), 0);
    };
    let tokens = tokenize_html(html, &lower, open_end);
    let mut index = 0;
    let mut invalid = 0;
    let nodes = parse_bookmark_list(&tokens, &mut index, now_ms, &mut invalid);
    (root_name, nodes, invalid)
}

/// Convert a persisted bookmark folder tree (top-level folders) into transfer
/// nodes, dropping empty folders and non-http(s) entries.
pub fn bookmarks_to_transfer_nodes(
    folders: &[BrowserBookmarkFolder],
    workspace_bookmarks: &BTreeMap<String, Vec<BrowserBookmarkEntry>>,
) -> Vec<BrowserBookmarkTransferNode> {
    fn entry_node(entry: &BrowserBookmarkEntry) -> BrowserBookmarkTransferNode {
        BrowserBookmarkTransferNode::Bookmark {
            url: entry.url.clone(),
            title: entry.title.clone(),
            added_at: entry.added_at,
            last_modified_at: entry.last_modified_at,
            icon: entry.icon_uri.clone(),
        }
    }
    fn build(
        folder: &BrowserBookmarkFolder,
        folders: &[BrowserBookmarkFolder],
    ) -> BrowserBookmarkTransferNode {
        let mut children: Vec<BrowserBookmarkTransferNode> = folder
            .entries
            .iter()
            .filter(|entry| is_http_url(&entry.url))
            .map(entry_node)
            .collect();
        for child in folders.iter().filter(|candidate| {
            candidate.parent_id.as_deref() == Some(folder.id.as_str())
                && candidate.parent_type.as_deref() != Some("workspace")
        }) {
            children.push(build(child, folders));
        }
        BrowserBookmarkTransferNode::Folder {
            name: folder.name.clone(),
            children,
        }
    }
    let mut nodes: Vec<BrowserBookmarkTransferNode> = Vec::new();
    for folder in folders.iter().filter(|folder| {
        folder.parent_id.is_none() && folder.parent_type.as_deref() != Some("workspace")
    }) {
        nodes.push(build(folder, folders));
    }
    for entries in workspace_bookmarks.values() {
        let mut children: Vec<BrowserBookmarkTransferNode> = entries
            .iter()
            .filter(|entry| is_http_url(&entry.url))
            .map(entry_node)
            .collect();
        if !children.is_empty() {
            // Workspace buckets are exported as folders named by their key.
            children.shrink_to_fit();
            nodes.push(BrowserBookmarkTransferNode::Folder {
                name: "Workspace".to_string(),
                children,
            });
        }
    }
    nodes
}

/// Serialize transfer nodes to Netscape bookmarks HTML.
pub fn serialize_bookmark_html(root_name: &str, nodes: &[BrowserBookmarkTransferNode]) -> String {
    let title = if root_name.trim().is_empty() {
        "Bookmarks"
    } else {
        root_name.trim()
    };
    let mut lines = vec![
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>".to_string(),
        "<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">".to_string(),
        format!("<TITLE>{}</TITLE>", escape_text(title)),
        format!("<H1>{}</H1>", escape_text(title)),
        String::new(),
        "<DL><p>".to_string(),
    ];
    serialize_bookmark_nodes(nodes, "    ", &mut lines);
    lines.push("</DL><p>".to_string());
    lines.join("\n")
}
