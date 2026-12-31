/* One-shot AE-MCP ES3 diagnostic. Writes only %TEMP%\ae-mcp\diagnostic.txt. */
(function () {
    var root = Folder(Folder.temp.fsName + "/ae-mcp");
    if (!root.exists) root.create();
    var output = File(root.fsName + "/diagnostic.txt");
    function stage(name, value) {
        try { output.encoding = "UTF-8"; output.open("a"); output.writeln(name + "=" + value); output.close(); } catch (e) {}
    }
    try { if (output.exists) output.remove(); stage("initialization", "ok"); } catch (e0) { stage("initialization", "error"); }
    try { stage("date_getTime", String(new Date().getTime())); } catch (e1) { stage("date_getTime", "error"); }
    try { stage("json", (typeof JSON !== "undefined" && typeof JSON.parse === "function" && typeof JSON.stringify === "function") ? "native" : "missing"); } catch (e2) { stage("json", "error"); }
    try { stage("app_project", app.project ? "present" : "none"); } catch (e3) { stage("app_project", "error"); }
    try { stage("project_items", app.project ? String(app.project.numItems) : "0"); } catch (e4) { stage("project_items", "error"); }
    try { var comps = 0; if (app.project) for (var i=1; i<=app.project.numItems; i++) if (app.project.item(i) instanceof CompItem) comps++; stage("composition_scan", String(comps)); } catch (e5) { stage("composition_scan", "error"); }
    try { $.global.AE_MCP_DIAG_WRITE = stage; stage("schedule_setup", "ok"); var task = app.scheduleTask("$.global.AE_MCP_DIAG_WRITE('schedule_callback','ok');", 1000, false); stage("schedule_task_id", String(task)); } catch (e6) { stage("schedule_setup", "error"); }
}());
