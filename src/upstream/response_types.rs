#[derive(Debug)]
pub struct BinaryUpstreamResponse {
    pub body: bytes::Bytes,
    pub content_type: Option<String>,
    pub extra_headers: Vec<(String, String)>,
}

pub type NativeEventStream = std::pin::Pin<
    Box<
        dyn futures::Stream<
                Item = Result<
                    bytes::Bytes,
                    crate::protocol::stream_error::StreamError<rquest::Error>,
                >,
            > + Send,
    >,
>;
pub type StreamUsageHandle =
    std::sync::Arc<std::sync::Mutex<Option<crate::protocol::canonical::TokenUsage>>>;

pub enum UpstreamStreamingResponse {
    Http(rquest::Response),
    Native(reqwest::Response),
    NativeEvents(NativeEventStream),
    /// Validated internal usage is independent of the client's public usage subscription.
    NativeEventsWithUsage {
        stream: NativeEventStream,
        usage: StreamUsageHandle,
    },
    Bytes(
        std::pin::Pin<Box<dyn futures::Stream<Item = Result<bytes::Bytes, rquest::Error>> + Send>>,
    ),
}

impl UpstreamStreamingResponse {
    pub(crate) fn is_native_events(&self) -> bool {
        matches!(
            self,
            Self::NativeEvents(_) | Self::NativeEventsWithUsage { .. }
        )
    }

    pub(crate) fn split_native_usage(self) -> (Self, Option<StreamUsageHandle>) {
        match self {
            Self::NativeEventsWithUsage { stream, usage } => {
                (Self::NativeEvents(stream), Some(usage))
            }
            other => (other, None),
        }
    }
}
