//! Calling a tool in the session whose list of tools was looked at.

use super::*;

impl McpConnector {
    /// Calls the tool once `admitted` agrees with what the session lists. Only who holds the
    /// session changes that list, so the server is called as it was looked at.
    pub(super) async fn call_tool(
        &self,
        tool_name: &str,
        input: Value,
        admitted: Admitted<'_>,
    ) -> Result<Value, ToolError> {
        let guard = self.connected().await?;
        admitted()?;
        let service = guard
            .as_ref()
            .ok_or_else(|| ToolError::Unreachable(format!("{}: no session", self.id)))?;
        self.may_ask()?;

        if service.is_closed() || service.is_transport_closed() {
            return Err(ToolError::Unreachable(format!("{}: closed", self.id)));
        }

        let mut params = CallToolRequestParams::new(tool_name.to_string());
        if let Some(arguments) = input.as_object() {
            params = params.with_arguments(arguments.clone());
        }

        let result = tokio::time::timeout(self.call_timeout, service.call_tool(params))
            .await
            .map_err(|_| {
                ToolError::Lost(format!(
                    "MCP tool '{tool_name}' timed out after {:?}",
                    self.call_timeout
                ))
            })?
            .map_err(|e| self.describe_call_failure(e))?;

        serde_json::to_value(result)
            .inspect_err(|_| mcp_result_serialization_failure())
            .map_err(|e| ToolError::ExecutionFailed(e.to_string()))
    }
}
