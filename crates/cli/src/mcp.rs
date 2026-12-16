use std::{path::PathBuf, sync::LazyLock};

use anyhow::Result;
use rmcp::{
    ErrorData, ServerHandler, ServiceExt,
    handler::server::{router::tool::ToolRouter, wrapper::Parameters},
    model::*,
    schemars::{self, JsonSchema},
    tool, tool_handler, tool_router,
    transport::stdio,
};
use serde::Deserialize;

static TO_UNICODE: LazyLock<nyayapatra_converter_core::ProcessedRules> = LazyLock::new(|| {
    nyayapatra_converter_core::ProcessedRules::builtin(
        nyayapatra_converter_core::Direction::PreetiToUnicode,
    )
});
static TO_PREETI: LazyLock<nyayapatra_converter_core::ProcessedRules> = LazyLock::new(|| {
    nyayapatra_converter_core::ProcessedRules::builtin(
        nyayapatra_converter_core::Direction::UnicodeToPreeti,
    )
});

// or 1024 x 1024 1 MiB
const MAX_TEXT: usize = 1 << 20; // or 1024 x 1024  which equals 1 MiB

fn convert_text(
    direction: nyayapatra_converter_core::Direction,
    rules: &nyayapatra_converter_core::ProcessedRules,
    text: &str,
) -> CallToolResult {
    if text.len() > MAX_TEXT {
        return CallToolResult::error(vec![ContentBlock::text("Text is over the 1 MiB limit")]);
    }
    CallToolResult::success(vec![ContentBlock::text(direction.convert(rules, text))])
}

#[derive(Deserialize, JsonSchema)]
struct ConvertDocxRequest {
    /// Absolute path of the .docx to convert.
    input_path: PathBuf,
    /// Absolute path for the converted .docx. Must not exist yet.
    output_path: PathBuf,
    /// Conversion direction of the document.
    to: crate::Target,
}

#[derive(Deserialize, JsonSchema)]
struct ConvertTextRequest {
    /// Text to convert.
    text: String,
}

#[derive(Clone)]
pub struct NyayapatraMCP {
    tool_router: ToolRouter<NyayapatraMCP>,
}

#[tool_router(router = tool_router)]
impl NyayapatraMCP {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Convert Preeti font to Unicode",
        annotations(read_only_hint = true)
    )]
    async fn preeti_to_unicode(
        &self,
        Parameters(ConvertTextRequest { text }): Parameters<ConvertTextRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(convert_text(
            nyayapatra_converter_core::Direction::PreetiToUnicode,
            &TO_UNICODE,
            &text,
        ))
    }

    #[tool(
        description = "Convert Unicode font to Preeti",
        annotations(read_only_hint = true)
    )]
    async fn unicode_to_preeti(
        &self,
        Parameters(ConvertTextRequest { text }): Parameters<ConvertTextRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        Ok(convert_text(
            nyayapatra_converter_core::Direction::UnicodeToPreeti,
            &TO_PREETI,
            &text,
        ))
    }

    #[tool(
        description = "Convert a .docx file and save the result as a new file. Preview converter: body paragraphs and headings only."
    )]
    async fn convert_docx(
        &self,
        Parameters(ConvertDocxRequest {
            input_path,
            output_path,
            to,
        }): Parameters<ConvertDocxRequest>,
    ) -> Result<CallToolResult, ErrorData> {
        if !input_path.is_absolute() || !output_path.is_absolute() {
            return Ok(CallToolResult::error(vec![ContentBlock::text(
                "Paths must be absolute",
            )]));
        }
        if output_path.exists() {
            return Ok(CallToolResult::error(vec![ContentBlock::text(
                "Output file already exists",
            )]));
        }
        let saved = format!("Saved {}", output_path.display());
        let result = tokio::task::spawn_blocking(move || {
            crate::convert_document(to.into(), input_path, output_path)
        })
        .await
        .map_err(|e| ErrorData::internal_error(e.to_string(), None))?;
        Ok(match result {
            Ok(()) => CallToolResult::success(vec![ContentBlock::text(saved)]),
            Err(e) => CallToolResult::error(vec![ContentBlock::text(e)]),
        })
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for NyayapatraMCP {
    fn get_info(&self) -> ServerConfig {
        let mut info = ServerConfig::default();
        // Without this the server reports rmcp's own crate name and version
        // rather than its own.
        info.server_info = Implementation::new("nyayapatra", env!("CARGO_PKG_VERSION"));
        info.capabilities = ServerCapabilities::builder().enable_tools().build();
        info
    }
}

#[tokio::main]
pub async fn run() -> Result<()> {
    let service = NyayapatraMCP::new().serve(stdio()).await?;
    service.waiting().await?;
    Ok(())
}
