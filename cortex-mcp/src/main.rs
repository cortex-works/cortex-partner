use cortex_mcp::McpServer;

fn main() {
    let server = McpServer::new();

    // Log startup info to stderr (stdout is for MCP protocol)
    eprintln!("cortex-partner MCP server v0.1.0 starting on stdio");

    server.run();
}
