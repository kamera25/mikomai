//! Opaque FTP/TFTP attachments bypass vision, RAG, and model planning.
use crate::debug_trace;
use crate::error::{AppError, AppResult};
use crate::runtime_support::portable_app_data_dir;
use mikomai_core::port::OperationProposalPort;
use mikomai_core::OperationPlan;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;

pub(super) enum Outcome {
    Ask(String),
    Plan(Box<OperationPlan>, String),
}

pub(super) fn prepare(
    goal: &str,
    attachments: &[crate::chat_input::ChatAttachment],
    proposal: &dyn OperationProposalPort,
) -> AppResult<Option<Outcome>> {
    let Some(protocol) = mikomai_core::attachment_transfer::upload_protocol(goal) else {
        return Ok(None);
    };
    let label = protocol.label();
    let port = protocol.port();
    debug_trace::emit(
        "attachment_route",
        serde_json::json!({"purpose":protocol.tool(), "vision":false, "planner":false}),
    );
    let Some(target) = mikomai_core::attachment_transfer::upload_target(goal) else {
        return Ok(Some(Outcome::Ask(
            format!("### ❓ 確認要求\n{label}の送信先を1つ指定してください。添付画像の解析は行っていません。"),
        )));
    };
    let mut files: Vec<(String, Vec<u8>)> = attachments
        .iter()
        .map(|attachment| match attachment {
            crate::chat_input::ChatAttachment::Image { name, data, .. } => {
                (name.clone(), data.clone())
            }
            crate::chat_input::ChatAttachment::Text { name, text } => {
                (name.clone(), text.as_bytes().to_vec())
            }
            crate::chat_input::ChatAttachment::File { name, data, .. } => {
                (name.clone(), data.clone())
            }
        })
        .collect();
    let selected = if files.len() == 1 {
        Some(0)
    } else {
        let matches: Vec<_> = files
            .iter()
            .enumerate()
            .filter(|(_, (name, _))| goal.contains(name.as_str()))
            .map(|(index, _)| index)
            .collect();
        (matches.len() == 1).then(|| matches[0])
    };
    let Some(index) = selected else {
        return Ok(Some(Outcome::Ask("### ❓ 確認要求\nアップロードする添付ファイルを1つ指定してください。画像の解析は行っていません。".into())));
    };
    let (name, bytes) = files.swap_remove(index);
    if name.is_empty()
        || name.len() > 1024
        || name.contains(['/', '\\'])
        || name.chars().any(char::is_control)
    {
        return Err(AppError::internal("転送対象の添付ファイル名が不正です"));
    }
    let dir = portable_app_data_dir()?.join("artifacts/uploads");
    std::fs::create_dir_all(&dir)
        .map_err(|e| AppError::internal(format!("転送用の添付保存に失敗しました: {e}")))?;
    let path = dir.join(format!("{}.upload", uuid::Uuid::new_v4()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let staged = (|| -> AppResult<OperationPlan> {
        let mut file = options
            .open(&path)
            .map_err(|e| AppError::internal(format!("添付保存に失敗しました: {e}")))?;
        file.write_all(&bytes)
            .map_err(|e| AppError::internal(format!("添付保存に失敗しました: {e}")))?;
        file.sync_all()
            .map_err(|e| AppError::internal(format!("添付保存に失敗しました: {e}")))?;
        let digest: String = Sha256::digest(&bytes)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        let args = serde_json::json!({"local_path":path, "remote_path":name, "port":port, "mode":"octet", "attachment_sha256":digest, "attachment_bytes":bytes.len()});
        debug_trace::emit(
            "attachment_transfer",
            serde_json::json!({"target":target, "filename":name, "bytes":bytes.len(), "sha256":digest, "vision":false}),
        );
        mikomai_core::block_on(proposal.propose(
            &target,
            protocol.tool(),
            &args,
            &format!("添付ファイルを元のバイト列のまま{label}サーバーへアップロード"),
        ))
        .map_err(AppError::from)
    })();
    let plan = match staged {
        Ok(plan) => plan,
        Err(error) => {
            let _ = std::fs::remove_file(&path);
            return Err(error);
        }
    };
    let answer = format!("### ✅ 承認待ち\n添付ファイル「{name}」（{} bytes）を {target}:{port} へ{label}でアップロードする計画を作成しました。画像の解析は行わず、元のファイルをそのまま送信します。承認後に転送を開始します。", bytes.len());
    Ok(Some(Outcome::Plan(Box::new(plan), answer)))
}

/// Read once and pin verified bytes in the worker, closing the approval/I/O gap.
pub(super) fn read_verified(path: &str, expected: &str) -> AppResult<Vec<u8>> {
    let path = Path::new(path);
    if !path.is_absolute() {
        return Err(AppError::internal("添付の転送パスが不正です"));
    }
    let file = std::fs::File::open(path)
        .map_err(|e| AppError::internal(format!("転送対象を読み込めません: {e}")))?;
    if !file
        .metadata()
        .map_err(|e| AppError::internal(e.to_string()))?
        .is_file()
    {
        return Err(AppError::internal("転送対象は通常ファイルにしてください"));
    }
    let mut bytes = Vec::new();
    file.take(16 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| AppError::internal(e.to_string()))?;
    let actual: String = Sha256::digest(&bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if bytes.len() > 16 * 1024 * 1024 || actual != expected {
        return Err(AppError::invalid_state(
            "承認計画の作成後に添付ファイルが変わりました。計画を作り直してください。",
        ));
    }
    Ok(bytes)
}
