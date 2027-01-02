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
    var existingRuntime = $.global.AE_MCP_RUNTIME, existingAge = 999999, existingTask = false;
    if (existingRuntime) {
        if (existingRuntime.lastCallbackAt) existingAge = new Date().getTime() - existingRuntime.lastCallbackAt;
        existingTask = existingRuntime.taskId !== null && typeof existingRuntime.taskId !== "undefined";
        if (existingRuntime.active && existingTask && existingAge <= 5000) { log("duplicate_runtime", "active"); return; }
        if (existingTask) { try { app.cancelTask(existingRuntime.taskId); log("stale_runtime_cancel", "ok:" + existingRuntime.taskId); } catch (oldError) { log("stale_runtime_cancel_error", errorText(oldError)); } }
        existingRuntime.active = false;
        existingRuntime.taskId = null;
        existingRuntime.status = "stale";
        log("stale_runtime", "replaced:" + existingAge);
    }
    var runtime = {active:true,taskId:null,failureCount:0,status:"starting",callbackCount:0,lastCallbackAt:0,lastHeartbeatAt:0,lastSuccessfulPublicationAt:0,lastFailureReason:null,schedulerIntervalMs:250,heartbeatIntervalMs:1000,registrationCount:0};
    $.global.AE_MCP_RUNTIME = runtime;
    log("runtime_registration", "ok");
    var root = Folder(Folder.temp.fsName + "/ae-mcp");
    var requests = Folder(root.fsName + "/requests");
    var results = Folder(root.fsName + "/results");
    var cancel = Folder(root.fsName + "/cancel");
    var executions = Folder(root.fsName + "/executions");
    if (!root.exists) root.create();
    if (!requests.exists) requests.create();
    if (!results.exists) results.create();
    if (!cancel.exists) cancel.create();
    if (!executions.exists) executions.create();
    var generation = "jsx-" + new Date().getTime();
    var processing = false;
    var maxBytes = 256 * 1024;
    /* 250 ms polling bounds queue wait without running a second callback. */
    var nativeJsonAvailable = (typeof JSON !== "undefined" && typeof JSON.parse === "function" && typeof JSON.stringify === "function");
    log("json_check", nativeJsonAvailable ? "native_fallback_codec" : "missing_fallback_codec");
    log("directory_creation", (root.exists && requests.exists && results.exists && cancel.exists) ? "ok" : "failed");

    function jsonEscape(value) {
        var text = String(value), output = "\"", code, hex, i;
        for (i=0; i<text.length; i++) {
            code = text.charCodeAt(i);
            if (code === 34) output += "\\\"";
            else if (code === 92) output += "\\\\";
            else if (code === 8) output += "\\b";
            else if (code === 12) output += "\\f";
            else if (code === 10) output += "\\n";
            else if (code === 13) output += "\\r";
            else if (code === 9) output += "\\t";
            else if (code < 32) { hex=code.toString(16); while (hex.length<4) hex="0"+hex; output += "\\u"+hex; }
            else output += text.charAt(i);
        }
        return output + "\"";
    }
    function jsonStringify(value) {
        var type=typeof value, output, first, key, i;
        if (value === null) return "null";
        if (type === "string") return jsonEscape(value);
        if (type === "number") return (value !== value || value === Infinity || value === -Infinity) ? "null" : String(value);
        if (type === "boolean") return value ? "true" : "false";
        if (type !== "object") return "null";
        if (value instanceof Array) { output="["; for(i=0;i<value.length;i++){if(i>0)output+=",";output+=jsonStringify(value[i]);} return output+"]"; }
        output="{"; first=true;
        for (key in value) if (Object.prototype.hasOwnProperty.call(value,key) && typeof value[key] !== "function") { if(!first)output+=","; first=false; output+=jsonEscape(key)+":"+jsonStringify(value[key]); }
        return output+"}";
    }
    function jsonParse(text) {
        var index=0;
        function fail(message){throw "JSON parse error at " + index + ": " + message;}
        function whitespace(){while(index<text.length && (text.charAt(index)===" " || text.charAt(index)==="\t" || text.charAt(index)==="\r" || text.charAt(index)==="\n"))index++;}
        function stringValue(){var result="",quote,esc,hex; if(text.charAt(index)!=="\"")fail("string expected");index++;while(index<text.length){quote=text.charAt(index++);if(quote==="\"")return result;if(quote==="\\"){if(index>=text.length)fail("unfinished escape");esc=text.charAt(index++);if(esc==="\"")result+="\"";else if(esc==="\\")result+="\\";else if(esc==="/")result+="/";else if(esc==="b")result+="\b";else if(esc==="f")result+="\f";else if(esc==="n")result+="\n";else if(esc==="r")result+="\r";else if(esc==="t")result+="\t";else if(esc==="u"){hex=text.substr(index,4);if(!/^[0-9a-fA-F]{4}$/.test(hex))fail("bad unicode escape");result+=String.fromCharCode(parseInt(hex,16));index+=4;}else fail("bad escape");}else{if(quote.charCodeAt(0)<32)fail("control character");result+=quote;}}fail("unterminated string");}
        function numberValue(){var start=index,part;while(index<text.length && "-+0123456789.eE".indexOf(text.charAt(index))>=0)index++;part=text.substring(start,index);if(!/^-?(0|[1-9][0-9]*)(\.[0-9]+)?([eE][+-]?[0-9]+)?$/.test(part))fail("bad number");return parseFloat(part);}
        function value(){var c;whitespace();c=text.charAt(index);if(c==="\"")return stringValue();if(c==="{"){index++;return objectValue();}if(c==="["){index++;return arrayValue();}if(text.substr(index,4)==="true"){index+=4;return true;}if(text.substr(index,5)==="false"){index+=5;return false;}if(text.substr(index,4)==="null"){index+=4;return null;}if(c==="-" || (c>="0" && c<="9"))return numberValue();fail("value expected");}
        function arrayValue(){var result=[],c;whitespace();if(text.charAt(index)==="]"){index++;return result;}while(index<text.length){result.push(value());whitespace();c=text.charAt(index++);if(c==="]")return result;if(c!==",")fail("comma expected");}fail("unterminated array");}
        function objectValue(){var result={},key,c;whitespace();if(text.charAt(index)==="}"){index++;return result;}while(index<text.length){whitespace();key=stringValue();whitespace();if(text.charAt(index++)!==":")fail("colon expected");result[key]=value();whitespace();c=text.charAt(index++);if(c=== "}")return result;if(c!==",")fail("comma expected");}fail("unterminated object");}
        var result=value();whitespace();if(index!==text.length)fail("trailing data");return result;
    }

    function readDetailed(file) {
        var text, value;
        if (!file.exists) return {state:"missing",value:null};
        if (file.length > maxBytes) return {state:"oversized",value:null};
        file.encoding = "UTF-8";
        if (!file.open("r")) return {state:"unreadable",value:null};
        try { text=file.read(); file.close(); } catch (readError) { try { file.close(); } catch (ignored) {} return {state:"unreadable",value:null,detail:errorText(readError)}; }
        try { value=jsonParse(text); } catch (parseError) { return {state:"malformed",value:null,detail:errorText(parseError)}; }
        if (!value || typeof value !== "object") return {state:"incomplete",value:null};
        return {state:"ok",value:value};
    }
    function read(file) {
        var detailed=readDetailed(file);
        if (detailed.state !== "ok") { if(detailed.state!=="missing") log("read_"+detailed.state,file.fsName); return null; }
        return detailed.value;
    }
    function writeAtomic(file, value) {
        var tmp, encoded;
        try {
            encoded=jsonStringify(value); log("heartbeat_serialization", "ok:"+encoded.length);
            tmp=File(file.fsName + ".tmp-" + new Date().getTime()); tmp.encoding="UTF-8";
            if(!tmp.open("w")){log("file_open", "failed");return false;} log("file_open", "ok");
            tmp.write(encoded); tmp.close(); log("file_write", "ok"); log("file_close", "ok");
            if(file.exists && !file.remove()){log("file_remove", "failed");return false;}
            if(!tmp.rename(file.name)){log("file_rename", "failed");return false;} log("file_rename", "ok"); return true;
        } catch(e){log("serialization_or_write_error", errorText(e));try{if(tmp)tmp.close();}catch(ignored){}return false;}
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
        return {runtime_generation:generation,timestamp:new Date().getTime(),app_version:app.version,project:project,compositions:comps,runtime_status:runtime.status,callback_count:runtime.callbackCount,last_callback_at:runtime.lastCallbackAt,last_heartbeat_at:runtime.lastHeartbeatAt,scheduler_interval_ms:runtime.schedulerIntervalMs,heartbeat_interval_ms:runtime.heartbeatIntervalMs,last_successful_publication_at:runtime.lastSuccessfulPublicationAt||null,failure_reason:runtime.lastFailureReason,scheduler_task_id:runtime.taskId,scheduler_registration_count:runtime.registrationCount};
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
    function layerIdentifier(layer) {
        var id = null;
        try { if (typeof layer.id === "number" && !isNaN(layer.id)) id = layer.id; } catch (e) {}
        /* AE 16.1.1 can expose Layer.id as null; index is host-derived and numeric. */
        return id === null ? layer.index : id;
    }
    function layerSummary(layer) {
        var source = sourceInfo(layer);
        return {id:layerIdentifier(layer),index:layer.index,name:layer.name,source_type:source.source_type,source_name:source.source_name,in_point_seconds:layer.inPoint,out_point_seconds:layer.outPoint,enabled:layer.enabled,selected:layer.selected};
    }
    function findLayer(comp, id) { if (!comp) return null; for (var i=1; i<=comp.numLayers; i++) if (layerIdentifier(comp.layer(i)) === id) return comp.layer(i); return null; }
    function findMutationLayer(comp, id, expectedName, expectedIndex, expectedSourceType, expectedSourceName) { var match=null, nameCount=0, i, candidate, source; if(!comp || !expectedIndex || typeof expectedSourceType !== "string") return null; for(i=1;i<=comp.numLayers;i++){candidate=comp.layer(i);if(candidate.name===expectedName)nameCount++;} if(nameCount!==1)return null; for(i=1;i<=comp.numLayers;i++){candidate=comp.layer(i);source=sourceInfo(candidate);if(layerIdentifier(candidate)===id && candidate.index===expectedIndex && candidate.name===expectedName && source.source_type===expectedSourceType && source.source_name===expectedSourceName){if(match)return null;match=candidate;}} return match; }
    function transformValue(property, detail) { try { if (!property) return {supported:false,value:null,detail:detail}; return {supported:true,value:property.value,detail:"Read-only property value."}; } catch (e) { return {supported:false,value:null,detail:"Property is unavailable in this host: " + detail}; } }
    function transform(comp, layer) {
        var group = null; try { group = layer.property("ADBE Transform Group"); } catch (e) {}
        var position = null, scale = null, rotation = null, opacity = null, anchor = null;
        if (group) { anchor=group.property("ADBE Anchor Point"); position=group.property("ADBE Position"); scale=group.property("ADBE Scale"); rotation=group.property("ADBE Rotate Z") || group.property("ADBE Rotation"); opacity=group.property("ADBE Opacity"); }
        return {found:true,error_code:null,detail:"Read-only transform metadata.",layer_id:layerIdentifier(layer),position:transformValue(position,"position"),scale:transformValue(scale,"scale"),rotation:transformValue(rotation,"rotation"),opacity:transformValue(opacity,"opacity"),anchor_point:transformValue(anchor,"anchor_point")};
    }
    function projectItems() {
        var items=[]; if (!app.project) return items;
        for (var i=1; i<=app.project.numItems; i++) { var item=app.project.item(i), type="item"; if (item instanceof CompItem) type="composition"; else if (item instanceof FootageItem) type="footage"; else if (item instanceof FolderItem) type="folder"; items.push({id:item.id,name:item.name,item_type:type,parent_folder_id:item.parentFolder ? item.parentFolder.id : null,index:i}); }
        return items;
    }
    function page(items, pageNumber, pageSize) { var start=pageNumber*pageSize, output=[]; for (var i=start; i<items.length && output.length<pageSize; i++) output.push(items[i]); return output; }
    function finiteNumber(value) { return typeof value === "number" && isFinite(value); }
    function validName(value) { return typeof value === "string" && value.length > 0 && value.length <= 255; }
    function validColor(value) { return value instanceof Array && value.length === 3 && finiteNumber(value[0]) && finiteNumber(value[1]) && finiteNumber(value[2]) && value[0]>=0 && value[0]<=1 && value[1]>=0 && value[1]<=1 && value[2]>=0 && value[2]<=1; }
    function validDuration(value) { return finiteNumber(value) && value >= 0.001 && value <= 86400; }
    function validDimensions(width, height) { return finiteNumber(width) && finiteNumber(height) && width >= 1 && width <= 32768 && height >= 1 && height <= 32768; }
    function isMutationOperation(operation) { return operation === "create_composition" || operation === "create_text_layer" || operation === "create_solid_layer" || operation === "create_null_layer" || operation === "rename_layer" || operation === "delete_layer" || operation === "update_composition_settings" || operation === "set_layer_timing" || operation === "set_layer_transform" || operation === "set_keyframes"; }
    function executionFile(request) { return File(executions.fsName + "/" + request.request_id + ".json"); }
    function mutationStep(request, step) { if (!request._completed_steps) request._completed_steps=[]; request._completed_steps.push(step); }
    function executionMarker(request, state, result) { return {request_id:request.request_id,runtime_generation:generation,operation:request.operation,state:state,response:result}; }
    function priorExecution(request) {
        var detailed=readDetailed(executionFile(request)), marker, priorResponse;
        if (detailed.state === "missing") return null;
        if (detailed.state !== "ok") return response(request,"outcome_unknown",{completed_steps:[]},"execution_marker_"+detailed.state,"An existing mutation marker could not be read; execution was not replayed.");
        marker=detailed.value;
        if (marker.request_id !== request.request_id || marker.operation !== request.operation || marker.runtime_generation !== generation) return response(request,"outcome_unknown",{completed_steps:[]},"execution_marker_identity_mismatch","An existing mutation marker belongs to a different request, operation, or runtime; execution was not replayed.");
        if (marker.state !== "started" && marker.state !== "finished") return response(request,"outcome_unknown",{completed_steps:[]},"execution_marker_incomplete","An existing mutation marker has no valid lifecycle state; execution was not replayed.");
        priorResponse=marker.response;
        if (!priorResponse || priorResponse.request_id !== request.request_id || priorResponse.operation !== request.operation || priorResponse.runtime_generation !== generation) return response(request,"outcome_unknown",{completed_steps:[]},"execution_marker_incomplete","An existing mutation marker has no valid correlated response; execution was not replayed.");
        return priorResponse;
    }
    function writeGuard(request) {
        if (!app.project || !app.project.file) return "No project is open.";
        if (request.payload.authorization !== "AE_MCP_WRITE_AUTHORIZED") return "Invalid write authorization.";
        if (request.payload.project_path !== app.project.file.fsName) return "Project identity does not match the authorized path.";
        return null;
    }
    function mutationResponse(request, outcome, data, code, detail) { return response(request,outcome,data,code,detail); }
    function executeMutation(request, label, callback) {
        var guardError=writeGuard(request), begun=false;
        if (guardError) return mutationResponse(request,"rejected",null,"write_guard",guardError);
        request._completed_steps=[]; request._partial_data=null;
        try { app.beginUndoGroup(label); begun=true; request._mutation_started=true; var result=callback(); if(result && typeof result === "object") result.completed_steps=request._completed_steps; return mutationResponse(request,"completed",result,null,"Mutation completed in a single undo group; rollback is not guaranteed."); }
        catch (mutationError) { var partial=request._completed_steps && request._completed_steps.length>0, partialData=request._partial_data || {}; partialData.completed_steps=request._completed_steps || []; partialData.mutation_started=request._mutation_started===true; return mutationResponse(request,partial?"partially_completed":"outcome_unknown",partialData,"mutation_failed",(partial?"Mutation partially completed: ":"Mutation outcome is unknown: ")+errorText(mutationError)); }
        finally { if (begun) { try { app.endUndoGroup(); } catch (endError) { log("undo_group_cleanup_error",errorText(endError)); } } }
    }
    function createComposition(request) {
        var p=request.payload, comp;
        if (!validName(p.name) || !validDimensions(p.width,p.height) || !validDuration(p.duration_seconds) || !finiteNumber(p.frame_rate) || p.frame_rate<=0 || p.frame_rate>1000 || !validColor(p.background_color)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid composition parameters.");
        return executeMutation(request,"AE-MCP create composition",function(){ comp=app.project.items.addComp(p.name,p.width,p.height,1,p.duration_seconds,p.frame_rate); mutationStep(request,"composition_created"); comp.bgColor=p.background_color; mutationStep(request,"background_color_applied"); return {composition_id:comp.id,name:comp.name,width:comp.width,height:comp.height,frame_rate:comp.frameRate,duration_seconds:comp.duration}; });
    }
    function createTextLayer(request) {
        var p=request.payload, comp=findComp(p.composition_id), layer;
        if (!comp) return mutationResponse(request,"rejected",null,"invalid_composition_id","Composition ID was not found.");
        if (!validName(p.name) || typeof p.text !== "string" || p.text.length>100000 || (p.position && !(p.position instanceof Array) || p.position && (p.position.length!==2 && p.position.length!==3)) || (p.font_size !== null && typeof p.font_size !== "undefined" && (!finiteNumber(p.font_size) || p.font_size<0.1 || p.font_size>10000))) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid text layer parameters.");
        return executeMutation(request,"AE-MCP create text layer",function(){ var fontSupported=true; layer=comp.layers.addText(p.text); mutationStep(request,"text_layer_created"); request._partial_data={composition_id:comp.id,layer_id:layerIdentifier(layer)}; layer.name=p.name; mutationStep(request,"text_layer_renamed"); if(p.position){try{layer.property("ADBE Transform Group").property("ADBE Position").setValue(p.position);mutationStep(request,"text_position_applied");}catch(positionError){throw "Initial position could not be applied: " + errorText(positionError);}} if(p.font_size !== null && typeof p.font_size !== "undefined"){try{var doc=layer.property("ADBE Text Properties").property("ADBE Text Document").value;doc.fontSize=p.font_size;layer.property("ADBE Text Properties").property("ADBE Text Document").setValue(doc);mutationStep(request,"font_size_applied");}catch(fontError){throw "Font size could not be applied: " + errorText(fontError);}} return {composition_id:comp.id,layer_id:layerIdentifier(layer),name:layer.name,text:p.text,font_supported:fontSupported}; });
    }
    function createSolidLayer(request) {
        var p=request.payload, comp=findComp(p.composition_id), layer;
        if (!comp) return mutationResponse(request,"rejected",null,"invalid_composition_id","Composition ID was not found.");
        if (!validName(p.name) || !validDimensions(p.width,p.height) || !validColor(p.color) || !validDuration(p.duration_seconds)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid solid layer parameters.");
        return executeMutation(request,"AE-MCP create solid layer",function(){layer=comp.layers.addSolid(p.color,p.name,p.width,p.height,1,p.duration_seconds);mutationStep(request,"solid_layer_created");return {composition_id:comp.id,layer_id:layerIdentifier(layer),name:layer.name,width:p.width,height:p.height,duration_seconds:p.duration_seconds};});
    }
    function createNullLayer(request) {
        var p=request.payload, comp=findComp(p.composition_id), layer;
        if (!comp) return mutationResponse(request,"rejected",null,"invalid_composition_id","Composition ID was not found.");
        if (!validName(p.name) || (p.duration_seconds !== null && typeof p.duration_seconds !== "undefined" && !validDuration(p.duration_seconds))) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid null layer parameters.");
        return executeMutation(request,"AE-MCP create null layer",function(){layer=(p.duration_seconds !== null && typeof p.duration_seconds !== "undefined") ? comp.layers.addNull(p.duration_seconds) : comp.layers.addNull();mutationStep(request,"null_layer_created");layer.name=p.name;mutationStep(request,"null_layer_renamed");return {composition_id:comp.id,layer_id:layerIdentifier(layer),name:layer.name};});
    }
    function mutationTarget(request) {
        var p=request.payload, comp=findComp(p.composition_id), layer;
        if (!comp) return {error:mutationResponse(request,"rejected",null,"invalid_composition_id","Composition ID was not found.")};
        layer=findMutationLayer(comp,p.layer_id,p.expected_name,p.expected_index,p.expected_source_type,p.expected_source_name);
        if (!layer) return {error:mutationResponse(request,"rejected",null,"ambiguous_layer_target","Layer target identity could not be established uniquely from current ID, index, name, and source metadata.")};
        return {comp:comp,layer:layer};
    }
    function propertyForLayer(layer, property) {
        var group=layer.property("ADBE Transform Group");
        if (!group) return null;
        if (property === "position") return group.property("ADBE Position");
        if (property === "scale") return group.property("ADBE Scale");
        if (property === "rotation") return group.property("ADBE Rotate Z") || group.property("ADBE Rotation");
        if (property === "opacity") return group.property("ADBE Opacity");
        return null;
    }
    function validProperty(property) { return property === "position" || property === "scale" || property === "rotation" || property === "opacity"; }
    function expectedDimensions(request) { return request.payload.is_3d ? 3 : 2; }
    function validatePropertyValue(property, value, dimensions) {
        var i;
        if (property === "position" || property === "scale") { if (!(value instanceof Array) || value.length !== dimensions) return false; for(i=0;i<value.length;i++) if(!finiteNumber(value[i])) return false; return true; }
        if (property === "opacity") return finiteNumber(value) && value>=0 && value<=100;
        return finiteNumber(value);
    }
    function updateCompositionSettings(request) {
        var p=request.payload, comp=findComp(p.composition_id), changed=false;
        if (!comp) return mutationResponse(request,"rejected",null,"invalid_composition_id","Composition ID was not found.");
        if (p.width !== null && typeof p.width !== "undefined") { if(p.width<1 || p.width>32768) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid width."); changed=true; }
        if (p.height !== null && typeof p.height !== "undefined") { if(p.height<1 || p.height>32768) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid height."); changed=true; }
        if (p.duration_seconds !== null && typeof p.duration_seconds !== "undefined") { if(!validDuration(p.duration_seconds)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid duration."); changed=true; }
        if (p.frame_rate !== null && typeof p.frame_rate !== "undefined") { if(!finiteNumber(p.frame_rate) || p.frame_rate<=0 || p.frame_rate>1000) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid frame rate."); changed=true; }
        if (!changed) return mutationResponse(request,"rejected",null,"invalid_parameters","At least one composition setting is required.");
        return executeMutation(request,"AE-MCP update composition settings",function(){if(p.width!==null&&typeof p.width!=="undefined"){comp.width=p.width;mutationStep(request,"width_applied");}if(p.height!==null&&typeof p.height!=="undefined"){comp.height=p.height;mutationStep(request,"height_applied");}if(p.duration_seconds!==null&&typeof p.duration_seconds!=="undefined"){comp.duration=p.duration_seconds;mutationStep(request,"duration_applied");}if(p.frame_rate!==null&&typeof p.frame_rate!=="undefined"){comp.frameRate=p.frame_rate;mutationStep(request,"frame_rate_applied");}return {composition_id:comp.id,width:comp.width,height:comp.height,duration_seconds:comp.duration,frame_rate:comp.frameRate};});
    }
    function setLayerTiming(request) {
        var p=request.payload, target=mutationTarget(request), layer, comp;
        if (target.error) return target.error;
        layer=target.layer;comp=target.comp;
        if (p.in_point_seconds===null&&p.out_point_seconds===null&&p.start_time_seconds===null) return mutationResponse(request,"rejected",null,"invalid_parameters","At least one timing value is required.");
        if (p.in_point_seconds!==null&&typeof p.in_point_seconds!=="undefined"&&(!finiteNumber(p.in_point_seconds)||p.in_point_seconds<0||p.in_point_seconds>comp.duration)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid in point.");
        if (p.out_point_seconds!==null&&typeof p.out_point_seconds!=="undefined"&&(!finiteNumber(p.out_point_seconds)||p.out_point_seconds<0||p.out_point_seconds>comp.duration)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid out point.");
        if (p.in_point_seconds!==null&&p.out_point_seconds!==null&&p.in_point_seconds>=p.out_point_seconds) return mutationResponse(request,"rejected",null,"invalid_parameters","In point must be before out point.");
        return executeMutation(request,"AE-MCP set layer timing",function(){if(p.start_time_seconds!==null&&typeof p.start_time_seconds!=="undefined"){if(!finiteNumber(p.start_time_seconds)||p.start_time_seconds<-86400||p.start_time_seconds>86400)throw "Invalid start time.";layer.startTime=p.start_time_seconds;mutationStep(request,"start_time_applied");}if(p.in_point_seconds!==null&&typeof p.in_point_seconds!=="undefined"){layer.inPoint=p.in_point_seconds;mutationStep(request,"in_point_applied");}if(p.out_point_seconds!==null&&typeof p.out_point_seconds!=="undefined"){layer.outPoint=p.out_point_seconds;mutationStep(request,"out_point_applied");}return {composition_id:comp.id,layer_id:layerIdentifier(layer),in_point_seconds:layer.inPoint,out_point_seconds:layer.outPoint,start_time_seconds:layer.startTime};});
    }
    function setLayerTransform(request) {
        var p=request.payload,target=mutationTarget(request),layer,comp,dimensions,group,position,scale,rotation,opacity;
        if (target.error) return target.error;
        layer=target.layer;comp=target.comp;dimensions=p.is_3d?3:2;
        if (!!layer.threeDLayer !== !!p.is_3d) return mutationResponse(request,"rejected",null,"transform_dimension_mismatch","Requested 2D/3D mode does not match the current layer.");
        if (p.position===null&&p.scale===null&&p.rotation===null&&p.opacity===null) return mutationResponse(request,"rejected",null,"invalid_parameters","At least one transform value is required.");
        if (p.position!==null&&typeof p.position!=="undefined"&&!validatePropertyValue("position",p.position,dimensions)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid position dimensions or values.");
        if (p.scale!==null&&typeof p.scale!=="undefined"&&!validatePropertyValue("scale",p.scale,dimensions)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid scale dimensions or values.");
        if (p.rotation!==null&&typeof p.rotation!=="undefined"&&!validatePropertyValue("rotation",p.rotation,1)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid rotation.");
        if (p.opacity!==null&&typeof p.opacity!=="undefined"&&!validatePropertyValue("opacity",p.opacity,1)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid opacity.");
        return executeMutation(request,"AE-MCP set layer transform",function(){if(p.position!==null&&typeof p.position!=="undefined"){position=propertyForLayer(layer,"position");if(!position)throw "Position is unsupported.";position.setValue(p.position);mutationStep(request,"position_applied");}if(p.scale!==null&&typeof p.scale!=="undefined"){scale=propertyForLayer(layer,"scale");if(!scale)throw "Scale is unsupported.";scale.setValue(p.scale);mutationStep(request,"scale_applied");}if(p.rotation!==null&&typeof p.rotation!=="undefined"){rotation=propertyForLayer(layer,"rotation");if(!rotation)throw "Rotation is unsupported.";rotation.setValue(p.rotation);mutationStep(request,"rotation_applied");}if(p.opacity!==null&&typeof p.opacity!=="undefined"){opacity=propertyForLayer(layer,"opacity");if(!opacity)throw "Opacity is unsupported.";opacity.setValue(p.opacity);mutationStep(request,"opacity_applied");}return {composition_id:comp.id,layer_id:layerIdentifier(layer),is_3d:!!layer.threeDLayer};});
    }
    function keyframeProperty(layer, property) { return propertyForLayer(layer,property); }
    function setKeyframes(request) {
        var p=request.payload,target=mutationTarget(request),layer,comp,prop,dimensions,i,kf,index,interp;
        if (target.error) return target.error;
        layer=target.layer;comp=target.comp;dimensions=p.is_3d?3:2;
        if (!validProperty(p.property)) return mutationResponse(request,"rejected",null,"unsupported_property","Property is not in the transform allowlist.");
        if (p.interpolation!=="linear"&&p.interpolation!=="hold") return mutationResponse(request,"rejected",null,"invalid_parameters","Interpolation must be linear or hold.");
        if (!(p.keyframes instanceof Array)||p.keyframes.length<1||p.keyframes.length>100) return mutationResponse(request,"rejected",null,"invalid_parameters","Keyframe count must be between 1 and 100.");
        for(i=0;i<p.keyframes.length;i++){kf=p.keyframes[i];if(!kf||!finiteNumber(kf.time_seconds)||kf.time_seconds<0||kf.time_seconds>86400||(i>0&&kf.time_seconds<=p.keyframes[i-1].time_seconds)||!validatePropertyValue(p.property,kf.value,dimensions))return mutationResponse(request,"rejected",null,"invalid_parameters","Keyframes must be ordered, bounded, and match the property dimensions.");}
        prop=keyframeProperty(layer,p.property);if(!prop)return mutationResponse(request,"rejected",null,"unsupported_property","Property is unavailable on this layer.");
        interp=p.interpolation==="hold"?KeyframeInterpolationType.HOLD:KeyframeInterpolationType.LINEAR;
        return executeMutation(request,"AE-MCP set keyframes",function(){for(i=0;i<p.keyframes.length;i++){kf=p.keyframes[i];prop.setValueAtTime(kf.time_seconds,kf.value);index=prop.nearestKeyIndex(kf.time_seconds);if(prop.setInterpolationTypeAtKey)prop.setInterpolationTypeAtKey(index,interp,interp);mutationStep(request,"keyframe_"+(i+1)+"_applied");}return {composition_id:comp.id,layer_id:layerIdentifier(layer),property:p.property,keyframe_count:p.keyframes.length,interpolation:p.interpolation};});
    }
    function interpolationName(value) { try { if(value===KeyframeInterpolationType.HOLD)return "hold"; if(value===KeyframeInterpolationType.LINEAR)return "linear"; } catch(e) {} return "unsupported"; }
    function getPropertyKeyframes(request) {
        var p=request.payload,comp=findComp(p.composition_id),layer,prop,count=[],i;
        if (!validProperty(p.property)) return response(request,"rejected",null,"unsupported_property","Property is not in the transform allowlist.");
        if (!comp) return response(request,"rejected",null,"invalid_composition_id","Composition ID was not found.");
        layer=findLayer(comp,p.layer_id);if(!layer)return response(request,"rejected",null,"invalid_layer_id","Layer ID was not found in the composition.");
        prop=keyframeProperty(layer,p.property);if(!prop)return response(request,"rejected",null,"unsupported_property","Property is unavailable on this layer.");
        try { if(prop.numKeys>100)return response(request,"rejected",null,"keyframe_limit","Keyframe count exceeds the read limit."); for(i=1;i<=prop.numKeys;i++)count.push({time_seconds:prop.keyTime(i),value:prop.keyValue(i),in_interpolation:interpolationName(prop.keyInInterpolationType(i)),out_interpolation:interpolationName(prop.keyOutInterpolationType(i))}); } catch(e) { return response(request,"rejected",null,"property_read_failed",errorText(e)); }
        return response(request,"completed",{found:true,error_code:null,detail:"Read-only keyframe metadata.",composition_id:comp.id,layer_id:layerIdentifier(layer),property:p.property,keyframes:count},null,"Read-only keyframe metadata.");
    }
    function renameLayer(request) {
        var p=request.payload, comp=findComp(p.composition_id), layer;
        if (!comp) return mutationResponse(request,"rejected",null,"invalid_composition_id","Composition ID was not found.");
        layer=findMutationLayer(comp,p.layer_id,p.expected_name,p.expected_index,p.expected_source_type,p.expected_source_name); if(!layer) return mutationResponse(request,"rejected",null,"ambiguous_layer_target","Layer target identity could not be established uniquely from ID, index, name, and source metadata.");
        if (!validName(p.expected_name) || !validName(p.new_name)) return mutationResponse(request,"rejected",null,"invalid_parameters","Invalid layer name.");
        if (layer.name !== p.expected_name || layer.index !== p.expected_index) return mutationResponse(request,"rejected",null,"target_mismatch","Layer target no longer matches expected identity.");
        return executeMutation(request,"AE-MCP rename layer",function(){var oldName=layer.name;layer.name=p.new_name;mutationStep(request,"layer_renamed");return {composition_id:comp.id,layer_id:layerIdentifier(layer),old_name:oldName,new_name:layer.name};});
    }
    function deleteLayer(request) {
        var p=request.payload, comp=findComp(p.composition_id), layer;
        if (!comp) return mutationResponse(request,"rejected",null,"invalid_composition_id","Composition ID was not found.");
        layer=findMutationLayer(comp,p.layer_id,p.expected_name,p.expected_index,p.expected_source_type,p.expected_source_name); if(!layer) return mutationResponse(request,"rejected",null,"ambiguous_layer_target","Layer target identity could not be established uniquely from ID, index, name, and source metadata.");
        if (p.confirmation !== "DELETE_LAYER") return mutationResponse(request,"rejected",null,"delete_confirmation_required","Delete requires confirmation=DELETE_LAYER.");
        if (layer.name !== p.expected_name) return mutationResponse(request,"rejected",null,"target_mismatch","Layer name no longer matches expected_name.");
        return executeMutation(request,"AE-MCP delete layer",function(){var oldName=layer.name, oldId=layerIdentifier(layer);layer.remove();mutationStep(request,"layer_deleted");return {composition_id:comp.id,layer_id:oldId,deleted_name:oldName};});
    }
    function response(request, outcome, data, code, detail) {
        return {protocol_version:2,request_id:request.request_id,runtime_generation:generation,operation:request.operation,outcome:outcome,data:data,error_code:code,detail:detail,host_received_unix_ms:request._host_received_unix_ms || null,host_completed_unix_ms:new Date().getTime()};
    }
    function handle(request, file) {
        request._host_received_unix_ms = new Date().getTime();
        var cancelFile = File(cancel.fsName + "/" + request.request_id + ".cancel");
        if (cancelFile.exists) return response(request, "cancelled_before_execution", null, "cancelled", "Cancelled before host execution.");
        if (request.protocol_version !== 2) return response(request, "rejected", null, "protocol_version", "Unsupported mailbox protocol version.");
        if (request.runtime_generation && request.runtime_generation !== generation) return response(request, "rejected", null, "stale_generation", "Request belongs to an older AE runtime.");
        if (new Date().getTime() > request.deadline_unix_ms) return response(request, "cancelled_before_execution", null, "deadline", "Request expired before host execution.");
        var snapshot = heartbeat();
        if (request.operation === "create_composition") return createComposition(request);
        if (request.operation === "create_text_layer") return createTextLayer(request);
        if (request.operation === "create_solid_layer") return createSolidLayer(request);
        if (request.operation === "create_null_layer") return createNullLayer(request);
        if (request.operation === "rename_layer") return renameLayer(request);
        if (request.operation === "delete_layer") return deleteLayer(request);
        if (request.operation === "update_composition_settings") return updateCompositionSettings(request);
        if (request.operation === "set_layer_timing") return setLayerTiming(request);
        if (request.operation === "set_layer_transform") return setLayerTransform(request);
        if (request.operation === "set_keyframes") return setKeyframes(request);
        if (request.operation === "get_property_keyframes") return getPropertyKeyframes(request);
        if (request.operation === "get_application_info") return response(request, "completed", {runtime_generation:generation,app_version:app.version}, null, "Read-only application metadata.");
        if (request.operation === "get_project_info") return response(request, "completed", snapshot.project || {open:false,name:null,path:null,dirty:null,item_count:null,detail:"No project is open."}, null, "Read-only project metadata.");
        if (request.operation === "list_compositions") return response(request, "completed", {project_open:snapshot.project ? snapshot.project.open : false,compositions:snapshot.compositions,truncated:false,detail:"Read-only composition metadata."}, null, "Read-only composition metadata.");
        if (request.operation === "get_composition_info") { var comp=findComp(request.payload.composition_id); if (!comp) return response(request,"rejected",null,"invalid_composition_id","Composition ID was not found."); return response(request,"completed",{found:true,error_code:null,detail:"Read-only composition metadata.",id:comp.id,name:comp.name,width:comp.width,height:comp.height,frame_rate:comp.frameRate,duration_seconds:comp.duration,layer_count:comp.numLayers,current_time_seconds:comp.time,work_area_start_seconds:comp.workAreaStart,work_area_duration_seconds:comp.workAreaDuration},null,"Read-only composition metadata."); }
        if (request.operation === "list_layers") { var c=findComp(request.payload.composition_id); if (!c) return response(request,"rejected",null,"invalid_composition_id","Composition ID was not found."); var size=request.payload.page_size, number=request.payload.page; if (size<1 || size>50) return response(request,"rejected",null,"invalid_page","page_size must be between 1 and 50."); var all=[]; for (var li=1;li<=c.numLayers;li++) all.push(layerSummary(c.layer(li))); return response(request,"completed",{composition_id:c.id,page:number,page_size:size,total:all.length,layers:page(all,number,size),detail:"Read-only layer metadata.",error_code:null},null,"Read-only layer metadata."); }
        if (request.operation === "get_layer_info" || request.operation === "get_layer_transform") { var lc=findComp(request.payload.composition_id), layer=findLayer(lc,request.payload.layer_id); if (!lc) return response(request,"rejected",null,"invalid_composition_id","Composition ID was not found."); if (!layer) return response(request,"rejected",null,"invalid_layer_id","Layer ID was not found in the composition."); if (request.operation === "get_layer_transform") return response(request,"completed",transform(lc,layer),null,"Read-only transform metadata."); var si=sourceInfo(layer); return response(request,"completed",{found:true,error_code:null,detail:"Read-only layer metadata.",layer:layerSummary(layer),source_metadata:si,flags:{three_d_layer:layer.threeDLayer,adjustment_layer:layer.adjustmentLayer,guide_layer:layer.guideLayer,locked:layer.locked,shy:layer.shy}},null,"Read-only layer metadata."); }
        if (request.operation === "list_project_items") { var ps=request.payload.page_size,pn=request.payload.page; if (ps<1 || ps>50) return response(request,"rejected",null,"invalid_page","page_size must be between 1 and 50."); var items=projectItems(); return response(request,"completed",{page:pn,page_size:ps,total:items.length,items:page(items,pn,ps),detail:"Read-only project item metadata.",error_code:null},null,"Read-only project item metadata."); }
        if (request.operation === "get_selection") { var active=(app.project && app.project.activeItem instanceof CompItem) ? app.project.activeItem : null, selectedLayers=[]; if(active) for(var sl=0;sl<active.selectedLayers.length;sl++) selectedLayers.push(layerSummary(active.selectedLayers[sl])); var selectedItems=[]; if(app.project && app.project.selection) for(var si2=0;si2<app.project.selection.length;si2++){var sel=app.project.selection[si2], resolved=null, resolvedIndex=0, resolvedType="item", ri; for(ri=1;ri<=app.project.numItems;ri++){if(app.project.item(ri).id===sel.id){resolved=app.project.item(ri);resolvedIndex=ri;break;}} if(resolved){if(resolved instanceof CompItem) resolvedType="composition"; else if(resolved instanceof FootageItem) resolvedType="footage"; else if(resolved instanceof FolderItem) resolvedType="folder";} selectedItems.push({id:sel.id,name:sel.name,item_type:resolvedType,parent_folder_id:resolved&&resolved.parentFolder?resolved.parentFolder.id:null,index:resolvedIndex});} return response(request,"completed",{active_composition_id:active?active.id:null,selected_layers:selectedLayers,selected_project_items:selectedItems,detail:"Read-only selection metadata.",error_code:null},null,"Read-only selection metadata."); }
        return response(request, "rejected", null, "operation_not_allowed", "Operation is not in the Phase 3 read-only allowlist.");
    }
    function processOne() {
        if (processing) return;
        processing = true;
        var entries = requests.getFiles("*.json");
        if (entries.length > 0) {
            var file = entries[0], request = read(file);
            if (request && request.request_id) {
                var result, mutation=isMutationOperation(request.operation), prior=mutation ? priorExecution(request) : null, markerOk=true;
                if (prior) result=prior;
                else if (mutation) {
                    markerOk=writeAtomic(executionFile(request),executionMarker(request,"started",null));
                    if (!markerOk) result=response(request,"outcome_unknown",{completed_steps:[]},"execution_tracking_failed","Mutation was not started because durable execution tracking could not be published.");
                    else {
                        result=handle(request,file);
                        if (!writeAtomic(executionFile(request),executionMarker(request,"finished",result))) result=response(request,"outcome_unknown",result.data,"execution_tracking_failed","Mutation executed, but its durable completion marker could not be published; do not replay.");
                    }
                } else result=handle(request,file);
                var published=writeAtomic(File(results.fsName + "/" + request.request_id + ".json"), result);
                if (published) { file.remove(); var c = File(cancel.fsName + "/" + request.request_id + ".cancel"); if (c.exists) c.remove(); }
                else log("response_publication_failed",request.request_id);
            }
        }
        processing = false;
    }
    function publishHeartbeat() {
        try { var snapshot = heartbeat(), published = writeAtomic(File(root.fsName + "/heartbeat.json"), snapshot); if(published){runtime.lastSuccessfulPublicationAt=new Date().getTime();runtime.lastFailureReason=null;}else{runtime.lastFailureReason="heartbeat_publication_failed";} log("heartbeat_write", published ? "ok" : "failed"); return published; } catch (e1) { runtime.lastFailureReason="heartbeat_exception:"+errorText(e1); log("heartbeat_error", errorText(e1)); return false; }
    }
    function suspend(reason) {
        runtime.status="suspended"; runtime.active=false; runtime.lastFailureReason=reason;
        if (runtime.taskId !== null) { try { app.cancelTask(runtime.taskId); runtime.taskId=null; log("scheduler_cleanup", "ok"); } catch (e4) { log("scheduler_cleanup_error", errorText(e4)); } }
        try { var statusFile=File(root.fsName+"/bridge-status.txt"); statusFile.encoding="UTF-8"; statusFile.open("w"); statusFile.writeln("state=suspended"); statusFile.writeln("reason="+reason); statusFile.close(); } catch (e5) { log("status_write_error", errorText(e5)); }
        log("scheduler_suspended", reason);
    }
    function tick() {
        try {
            var now = new Date().getTime(), heartbeatOk = true;
            if (!runtime.active) return;
            runtime.callbackCount++;
            runtime.lastCallbackAt = now;
            runtime.status = "running";
            if (runtime.lastHeartbeatAt === 0 || now - runtime.lastHeartbeatAt >= runtime.heartbeatIntervalMs) {
                runtime.lastHeartbeatAt = now;
                heartbeatOk = publishHeartbeat();
                if (heartbeatOk) { runtime.failureCount = 0; runtime.status = "ready"; }
                else { runtime.status = "degraded"; runtime.failureCount++; log("heartbeat_backoff", String(runtime.failureCount)); if(runtime.failureCount>=3){suspend("persistent_heartbeat_failure");return;} }
            }
            if (heartbeatOk) processOne();
            if (runtime.active && runtime.status === "running") runtime.status = "ready";
            log("callback_execution", "ok");
        } catch (e2) { runtime.status = "degraded"; runtime.lastFailureReason="callback_exception:"+errorText(e2); log("callback_error", errorText(e2)); runtime.failureCount++; if(runtime.failureCount>=3)suspend("persistent_callback_failure"); }
    }
    $.global.AE_MCP_TICK = tick;
    $.global.AE_MCP_STOP = function () { if (runtime.taskId !== null) { try { app.cancelTask(runtime.taskId); runtime.taskId=null; } catch (e) {} } runtime.active=false; runtime.status="stopped"; runtime.lastFailureReason="manual_stop"; log("runtime_stop", "manual"); };
    tick();
    try { runtime.taskId = app.scheduleTask("$.global.AE_MCP_TICK();", runtime.schedulerIntervalMs, true); runtime.registrationCount++; runtime.lastFailureReason=null; log("scheduling", "ok:" + runtime.taskId + ":" + runtime.schedulerIntervalMs); } catch (e3) { runtime.status="degraded"; runtime.lastFailureReason="scheduling_exception:"+errorText(e3); log("scheduling_error", errorText(e3)); runtime.active=false; }
}());
