/* AE-MCP Phase 3 read-only mailbox adapter. No client script text is executed. */
(function () {
    var logRoot = Folder(Folder.temp.fsName + "/ae-mcp");
    if (!logRoot.exists) { try { logRoot.create(); } catch (e0) {} }
    var logFile = File(logRoot.fsName + "/bridge-init.log");
    var logCount = 0, logLimit = 64;
    function errorText(error) {
        var text = "error";
        try { if (error.name) text = error.name; if (error.description) text += ": " + error.description; else if (error.message) text += ": " + error.message; if (error.line) text += " line=" + error.line; } catch (ignored) {}
        return text;
    }
    function log(stage, value) {
        if (logCount >= logLimit) return;
        logCount++;
        try { logFile.encoding = "UTF-8"; if (logFile.open("a")) { logFile.writeln(stage + "=" + value); logFile.close(); } } catch (ignored) {}
    }
    log("entry", "ok");
    if ($.global.AE_MCP_RUNTIME && $.global.AE_MCP_RUNTIME.active && $.global.AE_MCP_RUNTIME.taskId !== null && typeof $.global.AE_MCP_RUNTIME.taskId !== "undefined") { log("duplicate_runtime", "active"); return; }
    if ($.global.AE_MCP_RUNTIME && $.global.AE_MCP_RUNTIME.active) { log("stale_runtime", "cleared"); $.global.AE_MCP_RUNTIME.active = false; }
    var runtime = {active:true,taskId:null};
    $.global.AE_MCP_RUNTIME = runtime;
    log("runtime_registration", "ok");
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
    var jsonAvailable = (typeof JSON !== "undefined" && typeof JSON.parse === "function" && typeof JSON.stringify === "function");
    log("json_check", jsonAvailable ? "native" : "missing");
    log("directory_creation", (root.exists && requests.exists && results.exists && cancel.exists) ? "ok" : "failed");

    function read(file) {
        if (!jsonAvailable) return null;
        if (!file.exists || file.length > maxBytes) return null;
        file.encoding = "UTF-8";
        if (!file.open("r")) return null;
        var text = file.read(); file.close();
        try { return JSON.parse(text); } catch (e) { return null; }
    }
    function writeAtomic(file, value) {
        if (!jsonAvailable) return false;
        var tmp = File(file.fsName + ".tmp-" + new Date().getTime());
        tmp.encoding = "UTF-8"; if (!tmp.open("w")) return false;
        tmp.write(JSON.stringify(value)); tmp.close();
        if (file.exists) file.remove();
        return tmp.rename(file.name);
    }
    function heartbeat() {
        log("heartbeat_begin", "ok");
        var comps = [], project = null;
        if (app.project) {
            project = {open:true, name:app.project.file ? app.project.file.name : null, path:app.project.file ? app.project.file.fsName : null, dirty:null, item_count:app.project.numItems, detail:"Read-only project metadata."};
            for (var i=1; i<=app.project.numItems && comps.length<100; i++) {
                var item = app.project.item(i);
                if (item instanceof CompItem) comps.push({name:item.name,id:item.id,width:item.width,height:item.height,duration_seconds:item.duration,frame_rate:item.frameRate});
            }
        }
        log("heartbeat_snapshot", project ? "project_present" : "no_project");
        return {runtime_generation:generation,timestamp:new Date().getTime(),app_version:app.version,project:project,compositions:comps};
    }
    function findComp(id) {
        if (!app.project) return null;
        for (var i=1; i<=app.project.numItems; i++) if (app.project.item(i) instanceof CompItem && app.project.item(i).id === id) return app.project.item(i);
        return null;
    }
    function sourceInfo(layer) {
        var source = null, type = "none", name = null;
        try { source = layer.source; if (source) { name = source.name; if (source instanceof FootageItem) type = "footage"; else if (source instanceof CompItem) type = "composition"; else type = "source"; } } catch (e) { type = "unsupported"; }
        return {source_type:type,source_name:name};
    }
    function layerSummary(layer) {
        var source = sourceInfo(layer);
        return {id:layer.id,index:layer.index,name:layer.name,source_type:source.source_type,source_name:source.source_name,in_point_seconds:layer.inPoint,out_point_seconds:layer.outPoint,enabled:layer.enabled,selected:layer.selected};
    }
    function findLayer(comp, id) { if (!comp) return null; for (var i=1; i<=comp.numLayers; i++) if (comp.layer(i).id === id) return comp.layer(i); return null; }
    function transformValue(property, detail) { try { if (!property) return {supported:false,value:null,detail:detail}; return {supported:true,value:property.value,detail:"Read-only property value."}; } catch (e) { return {supported:false,value:null,detail:"Property is unavailable in this host: " + detail}; } }
    function transform(comp, layer) {
        var group = null; try { group = layer.property("ADBE Transform Group"); } catch (e) {}
        var position = null, scale = null, rotation = null, opacity = null, anchor = null;
        if (group) { anchor=group.property("ADBE Anchor Point"); position=group.property("ADBE Position"); scale=group.property("ADBE Scale"); rotation=group.property("ADBE Rotate Z") || group.property("ADBE Rotation"); opacity=group.property("ADBE Opacity"); }
        return {found:true,error_code:null,detail:"Read-only transform metadata.",layer_id:layer.id,position:transformValue(position,"position"),scale:transformValue(scale,"scale"),rotation:transformValue(rotation,"rotation"),opacity:transformValue(opacity,"opacity"),anchor_point:transformValue(anchor,"anchor_point")};
    }
    function projectItems() {
        var items=[]; if (!app.project) return items;
        for (var i=1; i<=app.project.numItems; i++) { var item=app.project.item(i), type="item"; if (item instanceof CompItem) type="composition"; else if (item instanceof FootageItem) type="footage"; else if (item instanceof FolderItem) type="folder"; items.push({id:item.id,name:item.name,item_type:type,parent_folder_id:item.parentFolder ? item.parentFolder.id : null,index:i}); }
        return items;
    }
    function page(items, pageNumber, pageSize) { var start=pageNumber*pageSize, output=[]; for (var i=start; i<items.length && output.length<pageSize; i++) output.push(items[i]); return output; }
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
        if (request.operation === "get_composition_info") { var comp=findComp(request.payload.composition_id); if (!comp) return response(request,"rejected",null,"invalid_composition_id","Composition ID was not found."); return response(request,"completed",{found:true,error_code:null,detail:"Read-only composition metadata.",id:comp.id,name:comp.name,width:comp.width,height:comp.height,frame_rate:comp.frameRate,duration_seconds:comp.duration,layer_count:comp.numLayers,current_time_seconds:comp.time,work_area_start_seconds:comp.workAreaStart,work_area_duration_seconds:comp.workAreaDuration},null,"Read-only composition metadata."); }
        if (request.operation === "list_layers") { var c=findComp(request.payload.composition_id); if (!c) return response(request,"rejected",null,"invalid_composition_id","Composition ID was not found."); var size=request.payload.page_size, number=request.payload.page; if (size<1 || size>50) return response(request,"rejected",null,"invalid_page","page_size must be between 1 and 50."); var all=[]; for (var li=1;li<=c.numLayers;li++) all.push(layerSummary(c.layer(li))); return response(request,"completed",{composition_id:c.id,page:number,page_size:size,total:all.length,layers:page(all,number,size),detail:"Read-only layer metadata.",error_code:null},null,"Read-only layer metadata."); }
        if (request.operation === "get_layer_info" || request.operation === "get_layer_transform") { var lc=findComp(request.payload.composition_id), layer=findLayer(lc,request.payload.layer_id); if (!lc) return response(request,"rejected",null,"invalid_composition_id","Composition ID was not found."); if (!layer) return response(request,"rejected",null,"invalid_layer_id","Layer ID was not found in the composition."); if (request.operation === "get_layer_transform") return response(request,"completed",transform(lc,layer),null,"Read-only transform metadata."); var si=sourceInfo(layer); return response(request,"completed",{found:true,error_code:null,detail:"Read-only layer metadata.",layer:layerSummary(layer),source_metadata:si,flags:{three_d_layer:layer.threeDLayer,adjustment_layer:layer.adjustmentLayer,guide_layer:layer.guideLayer,locked:layer.locked,shy:layer.shy}},null,"Read-only layer metadata."); }
        if (request.operation === "list_project_items") { var ps=request.payload.page_size,pn=request.payload.page; if (ps<1 || ps>50) return response(request,"rejected",null,"invalid_page","page_size must be between 1 and 50."); var items=projectItems(); return response(request,"completed",{page:pn,page_size:ps,total:items.length,items:page(items,pn,ps),detail:"Read-only project item metadata.",error_code:null},null,"Read-only project item metadata."); }
        if (request.operation === "get_selection") { var active=(app.project && app.project.activeItem instanceof CompItem) ? app.project.activeItem : null, selectedLayers=[]; if(active) for(var sl=0;sl<active.selectedLayers.length;sl++) selectedLayers.push(layerSummary(active.selectedLayers[sl])); var selectedItems=[]; if(app.project && app.project.selection) for(var si2=0;si2<app.project.selection.length;si2++){var sel=app.project.selection[si2];selectedItems.push({id:sel.id,name:sel.name,item_type:(sel instanceof CompItem)?"composition":(sel instanceof FootageItem)?"footage":(sel instanceof FolderItem)?"folder":"item",parent_folder_id:sel.parentFolder?sel.parentFolder.id:null,index:sel.index});} return response(request,"completed",{active_composition_id:active?active.id:null,selected_layers:selectedLayers,selected_project_items:selectedItems,detail:"Read-only selection metadata."},null,"Read-only selection metadata."); }
        return response(request, "rejected", null, "operation_not_allowed", "Operation is not in the Phase 3 read-only allowlist.");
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
    function publishHeartbeat() {
        try { var snapshot = heartbeat(); var published = writeAtomic(File(root.fsName + "/heartbeat.json"), snapshot); log("heartbeat_write", published ? "ok" : "failed"); } catch (e1) { log("heartbeat_error", errorText(e1)); }
    }
    function tick() {
        try { publishHeartbeat(); processOne(); log("callback_execution", "ok"); } catch (e2) { log("callback_error", errorText(e2)); }
    }
    $.global.AE_MCP_TICK = tick;
    $.global.AE_MCP_STOP = function () { if (runtime.taskId !== null) { try { app.cancelTask(runtime.taskId); } catch (e) {} } runtime.active=false; };
    tick();
    try { runtime.taskId = app.scheduleTask("$.global.AE_MCP_TICK();", 1000, true); log("scheduling", "ok:" + runtime.taskId); } catch (e3) { log("scheduling_error", errorText(e3)); runtime.active=false; }
}());
