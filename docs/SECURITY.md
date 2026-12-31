# Security

Only allowlisted read-only tools are exposed. Client input is schema-validated and limited to stable numeric IDs plus bounded page parameters; arbitrary script execution and shell execution are absent. The JSX adapter contains no `eval`, uses ES3-compatible syntax, handles absent native JSON without modal alerts, accepts only typed mailbox operations, rejects unknown protocol versions/generations and invalid identifiers, enforces payload/page limits, and writes only project-owned heartbeat/result files under the per-user temp directory. Requests and responses use UUID correlation and atomic temporary-file publication. The installer refuses to overwrite an existing bridge file and supports dry-run/removal.

Enable manually in After Effects: `Edit > Preferences > Scripting & Expressions > Allow Scripts to Write Files and Access Network`, then restart After Effects. AE-MCP does not change that setting or any Adobe binary.

