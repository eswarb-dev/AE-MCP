/* AE-MCP Phase 2 read-only mailbox adapter. No client script text is executed. */
(function () {
    var root = Folder(Folder.temp.fsName + "/ae-mcp");
    var requests = Folder(root.fsName + "/requests");
    var results = Folder(root.fsName + "/results");
    var cancel = Folder(root.fsName + "/cancel");
    if (!root.exists) root.create();
    if (!requests.exists) requests.create();
    if (!results.exists) results.create();
    if (!cancel.exists) cancel.create();
    var generation = "jsx-" + new Date().getTime();
    var processing = false;
    var maxBytes = 256 * 1024;

    function read(file) {
        if (!file.exists || file.length > maxBytes) return null;
        file.encoding = "UTF-8";
        if (!file.open("r")) return null;
        var text = file.read(); file.close();
        try { return JSON.parse(text); } catch (e) { return null; }
    }
    function writeAtomic(file, value) {
        var tmp = File(file.fsName + ".tmp-" + new Date().getTime());
        tmp.encoding = "UTF-8"; if (!tmp.open("w")) return false;
        tmp.write(JSON.stringify(value)); tmp.close();
        if (file.exists) file.remove();
        return tmp.rename(file.name);
    }
    function heartbeat() {
        var comps = [], project = null;
        if (app.project) {
            project = {open:true, name:app.project.file ? app.project.file.name : null, path:app.project.file ? app.project.file.fsName : null, dirty:null, item_count:app.project.numItems, detail:"Read-only project metadata."};
            for (var i=1; i<=app.project.numItems && comps.length<100; i++) {
                var item = app.project.item(i);
                if (item instanceof CompItem) comps.push({name:item.name,id:item.id,width:item.width,height:item.height,duration_seconds:item.duration,frame_rate:item.frameRate});
            }
        }
        return {runtime_generation:generation,timestamp:new Date().toISOString(),app_version:app.version,project:project,compositions:comps};
    }
    function response(request, outcome, data, code, detail) {
        return {protocol_version:2,request_id:request.request_id,runtime_generation:generation,operation:request.operation,outcome:outcome,data:data,error_code:code,detail:detail};
    }
    function handle(request, file) {
        var cancelFile = File(cancel.fsName + "/" + request.request_id + ".cancel");
        if (cancelFile.exists) return response(request, "cancelled_before_execution", null, "cancelled", "Cancelled before host execution.");
        if (request.protocol_version !== 2) return response(request, "rejected", null, "protocol_version", "Unsupported mailbox protocol version.");
        if (request.runtime_generation && request.runtime_generation !== generation) return response(request, "rejected", null, "stale_generation", "Request belongs to an older AE runtime.");
        if (new Date().getTime() > request.deadline_unix_ms) return response(request, "cancelled_before_execution", null, "deadline", "Request expired before host execution.");
        var snapshot = heartbeat();
        if (request.operation === "get_application_info") return response(request, "completed", {runtime_generation:generation,app_version:app.version}, null, "Read-only application metadata.");
        if (request.operation === "get_project_info") return response(request, "completed", snapshot.project || {open:false,name:null,path:null,dirty:null,item_count:null,detail:"No project is open."}, null, "Read-only project metadata.");
        if (request.operation === "list_compositions") return response(request, "completed", {project_open:snapshot.project ? snapshot.project.open : false,compositions:snapshot.compositions,truncated:false,detail:"Read-only composition metadata."}, null, "Read-only composition metadata.");
        return response(request, "rejected", null, "operation_not_allowed", "Operation is not in the Phase 2 allowlist.");
    }
    function processOne() {
        if (processing) return;
        processing = true;
        var entries = requests.getFiles("*.json");
        if (entries.length > 0) {
            var file = entries[0], request = read(file);
            if (request && request.request_id) {
                var result = handle(request, file);
                writeAtomic(File(results.fsName + "/" + request.request_id + ".json"), result);
                file.remove();
                var c = File(cancel.fsName + "/" + request.request_id + ".cancel"); if (c.exists) c.remove();
            }
        }
        processing = false;
    }
    function tick() { writeAtomic(File(root.fsName + "/heartbeat.json"), heartbeat()); processOne(); }
    $.global.AE_MCP_TICK = tick;
    tick();
    app.scheduleTask("$.global.AE_MCP_TICK();", 1000, true);
}());
