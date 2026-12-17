use std::{
    fs::{self, File},
    io::Write,
    path::{Path, PathBuf},
    sync::LazyLock,
};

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
    /// Target encoding: `unicode` for a Preeti document, `preeti` for a Unicode one.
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

fn save_docx(to: crate::Target, input: &Path, output: &Path) -> Result<(), String> {
    let rules = match to {
        crate::Target::Unicode => &TO_UNICODE,
        crate::Target::Preeti => &TO_PREETI,
    };
    let bytes = crate::convert_file(to.into(), rules, input)?;
    let error = |e| format!("cannot write {}: {e}", output.display());
    // create_new never replaces a file, even one made during the conversion.
    let mut file = File::create_new(output).map_err(error)?;
    file.write_all(&bytes).map_err(|e| {
        let _ = fs::remove_file(output);
        error(e)
    })
}

#[tool_router(router = tool_router)]
impl NyayapatraMCP {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "Convert Nepali text typed in the legacy Preeti font, which reads as ASCII gibberish (`g]kfn`), to Unicode Devanagari (`नेपाल`). Pass only Preeti text: English would be converted too. Up to 1 MiB.",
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
        description = "Convert Unicode Devanagari text (`नेपाल`) to the legacy Preeti font encoding (`g]kfn`), which reads correctly only in a Preeti font. Up to 1 MiB.",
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
        let result = tokio::task::spawn_blocking(move || save_docx(to, &input_path, &output_path))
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
pub async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let service = match NyayapatraMCP::new().serve(stdio()).await {
        Ok(service) => service,
        // stdin closed before the handshake
        Err(rmcp::service::ServerInitializeError::ConnectionClosed(_)) => return Ok(()),
        Err(e) => return Err(e.into()),
    };
    service.waiting().await?;
    Ok(())
}
