//! RAVL language server (T502): AVL files in editors over the Language Server
//! Protocol. The VS Code extension in `editors/vscode` starts it on stdio.
//!
//! This first version tracks open documents; diagnostics, outline and the
//! model tree come in later tasks (T503 onward, see `TASKS.md` Phase 7a).

pub mod document;

use std::collections::HashMap;

use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Notification as _,
};
use lsp_types::{
    InitializeResult, PositionEncodingKind, ServerCapabilities, ServerInfo,
    TextDocumentSyncCapability, TextDocumentSyncKind, TextDocumentSyncOptions, Uri,
};

pub use document::Document;

/// What the server can do; sent in its `initialize` answer.
pub fn capabilities() -> ServerCapabilities {
    ServerCapabilities {
        position_encoding: Some(PositionEncodingKind::UTF16),
        text_document_sync: Some(TextDocumentSyncCapability::Options(
            TextDocumentSyncOptions {
                open_close: Some(true),
                change: Some(TextDocumentSyncKind::INCREMENTAL),
                ..TextDocumentSyncOptions::default()
            },
        )),
        ..ServerCapabilities::default()
    }
}

/// The server's full `initialize` answer.
pub fn initialize_result() -> InitializeResult {
    InitializeResult {
        capabilities: capabilities(),
        server_info: Some(ServerInfo {
            name: "ravl-lsp".to_string(),
            version: Some(env!("CARGO_PKG_VERSION").to_string()),
        }),
    }
}

/// The server's state: the open documents.
#[derive(Debug, Default)]
pub struct Server {
    documents: HashMap<Uri, Document>,
    /// Problems the server met that the client should hear about (for
    /// example an edit that did not fit); drained by the main loop as log
    /// messages.
    pending_logs: Vec<String>,
}

impl Server {
    /// A server with no open documents.
    pub fn new() -> Self {
        Self::default()
    }

    /// An open document.
    pub fn document(&self, uri: &Uri) -> Option<&Document> {
        self.documents.get(uri)
    }

    /// How many documents are open.
    pub fn open_documents(&self) -> usize {
        self.documents.len()
    }

    /// Take the messages to log to the client.
    pub fn take_logs(&mut self) -> Vec<String> {
        std::mem::take(&mut self.pending_logs)
    }

    /// Handle one notification from the client.
    pub fn handle_notification(&mut self, n: Notification) {
        match n.method.as_str() {
            DidOpenTextDocument::METHOD => {
                if let Some(p) = params::<lsp_types::DidOpenTextDocumentParams>(&n) {
                    let d = p.text_document;
                    self.documents
                        .insert(d.uri, Document::new(d.text, d.version));
                }
            }
            DidChangeTextDocument::METHOD => {
                if let Some(p) = params::<lsp_types::DidChangeTextDocumentParams>(&n) {
                    let uri = p.text_document.uri;
                    match self.documents.get_mut(&uri) {
                        Some(doc) => {
                            if let Err(e) = doc.apply(&p.content_changes, p.text_document.version) {
                                self.pending_logs.push(format!(
                                    "ignored an edit to {}: {}",
                                    uri.as_str(),
                                    e.0
                                ));
                            }
                        }
                        None => self.pending_logs.push(format!(
                            "edit to a document that is not open: {}",
                            uri.as_str()
                        )),
                    }
                }
            }
            DidCloseTextDocument::METHOD => {
                if let Some(p) = params::<lsp_types::DidCloseTextDocumentParams>(&n) {
                    self.documents.remove(&p.text_document.uri);
                }
            }
            _ => {}
        }
    }

    /// Answer one request from the client (other than `initialize` and
    /// `shutdown`, which [`run`] handles).
    pub fn handle_request(&mut self, r: Request) -> Response {
        Response::new_err(
            r.id,
            ErrorCode::MethodNotFound as i32,
            format!("unknown request: {}", r.method),
        )
    }
}

fn params<P: serde::de::DeserializeOwned>(n: &Notification) -> Option<P> {
    serde_json::from_value(n.params.clone()).ok()
}

/// Run the server on a connection until the client shuts it down.
pub fn run(connection: &Connection) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let (id, _params) = connection.initialize_start()?;
    connection.initialize_finish(id, serde_json::to_value(initialize_result())?)?;
    let mut server = Server::new();
    for msg in &connection.receiver {
        match msg {
            Message::Request(r) => {
                if connection.handle_shutdown(&r)? {
                    return Ok(());
                }
                let resp = server.handle_request(r);
                connection.sender.send(Message::Response(resp))?;
            }
            Message::Notification(n) => server.handle_notification(n),
            Message::Response(_) => {}
        }
        for text in server.take_logs() {
            let log = Notification::new(
                lsp_types::notification::LogMessage::METHOD.to_string(),
                lsp_types::LogMessageParams {
                    typ: lsp_types::MessageType::WARNING,
                    message: text,
                },
            );
            connection.sender.send(Message::Notification(log))?;
        }
    }
    Ok(())
}
