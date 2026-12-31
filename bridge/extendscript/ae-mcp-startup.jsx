/* AE-MCP Phase 1 read-only heartbeat adapter. Project-owned; no eval or arbitrary script execution. */
(function () {
    var root = Folder(Folder.temp.fsName + "/ae-mcp");
    if (!root.exists) root.create();
    var generation = "jsx-" + new Date().getTime();
    function writeAtomic(name, text) {
        var tmp = File(root.fsName + "/." + name + ".tmp");
        var dst = File(root.fsName + "/" + name);
        tmp.encoding = "UTF-8"; tmp.open("w"); tmp.write(text); tmp.close();
        if (dst.exists) dst.remove(); tmp.rename(name);
    }
    function snapshot() {
        var comps = [], project = null;
        if (app.project) {
            project = {open:true, name:app.project.file ? app.project.file.name : null, path:app.project.file ? app.project.file.fsName : null, dirty:null, item_count:app.project.numItems, detail:"Read-only project metadata."};
            for (var i=1; i<=app.project.numItems && comps.length<100; i++) {
                var it=app.project.item(i); if (it instanceof CompItem) comps.push({name:it.name,id:it.id,width:it.width,height:it.height,duration_seconds:it.duration,frame_rate:it.frameRate});
            }
        }
        return JSON.stringify({runtime_generation:generation,timestamp:new Date().toISOString(),app_version:app.version,project:project,compositions:comps});
    }
    writeAtomic("heartbeat.json", snapshot());
    // scheduleTask evaluates in the host's global scope; retain the closure there.
    $.global.AE_MCP_SNAPSHOT = snapshot;
    app.scheduleTask("$.global.AE_MCP_SNAPSHOT();", 1000, true);
}());

