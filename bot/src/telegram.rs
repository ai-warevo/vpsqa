use std::{future::Future, time::Duration};

use teloxide::{
    Bot, RequestError,
    payloads::SendDocumentSetters,
    prelude::Requester,
    types::{ChatId, InputFile, Message, MessageId},
};

const SEND_ATTEMPTS: u32 = 5;
const RETRY_BASE: Duration = Duration::from_secs(1);
const RETRY_MAX: Duration = Duration::from_secs(30);

pub async fn send_text(bot: &Bot, chat_id: ChatId, text: String) -> Result<Message, RequestError> {
    with_retry(|| {
        let bot = bot.clone();
        let text = text.clone();
        async move { bot.send_message(chat_id, text).await }
    })
    .await
}

pub async fn send_document(
    bot: &Bot,
    chat_id: ChatId,
    filename: String,
    caption: String,
    bytes: Vec<u8>,
) -> Result<Message, RequestError> {
    let file = InputFile::memory(bytes).file_name(filename);

    with_retry(|| {
        let bot = bot.clone();
        let file = file.clone();
        let caption = caption.clone();
        async move { bot.send_document(chat_id, file).caption(caption).await }
    })
    .await
}

/// The password message should disappear, but a failed deletion must not block
/// unlocking or trigger an unbounded retry loop.
pub async fn delete_best_effort(bot: &Bot, chat_id: ChatId, message_id: MessageId) {
    let _ = bot.delete_message(chat_id, message_id).await;
}

async fn with_retry<F, Fut, T>(mut request: F) -> Result<T, RequestError>
where
    F: FnMut() -> Fut,
    Fut: Future<Output = Result<T, RequestError>>,
{
    let mut attempt = 0;
    loop {
        match request().await {
            Ok(value) => return Ok(value),
            Err(error) if !retryable(&error) || attempt + 1 >= SEND_ATTEMPTS => return Err(error),
            Err(error) => {
                sleep_before_retry(&error, attempt).await;
                attempt += 1;
            }
        }
    }
}

fn retryable(error: &RequestError) -> bool {
    matches!(
        error,
        RequestError::RetryAfter(_)
            | RequestError::Network(_)
            | RequestError::InvalidJson { .. }
            | RequestError::Io(_)
    )
}

async fn sleep_before_retry(error: &RequestError, attempt: u32) {
    let delay = match error {
        RequestError::RetryAfter(seconds) => seconds.duration() + Duration::from_millis(100),
        _ => RETRY_BASE
            .saturating_mul(1_u32 << attempt.min(5))
            .min(RETRY_MAX),
    };
    tokio::time::sleep(delay).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use teloxide::types::Seconds;

    fn api_error() -> RequestError {
        RequestError::Api(teloxide::ApiError::InvalidToken)
    }

    #[test]
    fn retries_transport_errors_but_not_api_errors() {
        assert!(retryable(&RequestError::RetryAfter(Seconds::from_seconds(
            1
        ))));
        assert!(!retryable(&api_error()));
        assert!(!retryable(&RequestError::MigrateToChatId(ChatId(1))));
    }
}
