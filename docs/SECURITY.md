# Security

Only allowlisted read-only tools are exposed. Client input is limited to empty, schema-validated objects; arbitrary script execution and shell execution are absent. The JSX adapter contains no `eval`, writes only the project-owned heartbeat under the per-user temp directory, and publishes via a temporary file rename. The installer refuses to overwrite an existing bridge file and supports dry-run/removal.

Enable manually in After Effects: `Edit > Preferences > Scripting & Expressions > Allow Scripts to Write Files and Access Network`, then restart After Effects. AE-MCP does not change that setting or any Adobe binary.

