-- Authenticated v5 studio command. Runs only on the serial plug-in worker.
local App=import "LrApplication"
local View=import "LrApplicationView"
local D=import "LrDevelopController"
local Date=import "LrDate"
local Tasks=import "LrTasks"
local Json=require "Json"
local Catalog=require "Catalog"
local Develop=require "Develop"
local Studio={}
local ranges={
    Shadows={"SplitToningShadowHue","SplitToningShadowSaturation","ColorGradeShadowLum"},
    Midtones={"ColorGradeMidtoneHue","ColorGradeMidtoneSat","ColorGradeMidtoneLum"},
    Highlights={"SplitToningHighlightHue","SplitToningHighlightSaturation","ColorGradeHighlightLum"},
    Global={"ColorGradeGlobalHue","ColorGradeGlobalSat","ColorGradeGlobalLum"}
}
local channels={Red=true,Orange=true,Yellow=true,Green=true,Aqua=true,Blue=true,Purple=true,Magenta=true}
local mixer={Hue="HueAdjustment",Saturation="SaturationAdjustment",Luminance="LuminanceAdjustment",Mono="GrayMixer"}
local actions={Panel=true,Basic=true,Sliders=true,Crop=true,Recipe=true,Filters=true,Preset=true,Remove=true}
local function activeMask(tool)
    if tool~="masking" then return nil end
    assert(D.getSelectedMask,"Mask identification unavailable")
    local id=D.getSelectedMask()
    assert(type(id)=="string" and id~="","Select a mask in Lightroom")
    return id
end
-- A newly selected ID is a candidate. The host has no completion token.
-- Only a user's explicit confirmation can turn it into a writable target.
local function observe(s,tool)
    if tool~="masking" then
        assert(not s.entered and tool==s.tool,"Mask creation cancelled")
        return
    end
    s.entered=true
    local id=D.getSelectedMask()
    if s.candidate then
        assert(id==s.candidate,"Mask selection changed. Relink explicitly.")
    elseif type(id)=="string" and id~="" and not s.before[id] then
        s.candidate=id
        s.firstSeen=Date.currentTime()
    end
end
local function guard(s)
    assert(s and s==_G.huefletchStudio and Date.currentTime()<s.expiry,"Reconnect Studio")
    assert(App.activeCatalog()==s.catalog and View.getCurrentModuleName()==s.module,"Catalog or module changed")
    if s.module=="library" then
        assert(require("Filters").source(s.catalog)==s.source,"Library source changed")
        return
    end
    local photo=s.catalog:getTargetPhoto()
    assert(photo and photo.localIdentifier==s.photoID and #s.catalog:getTargetPhotos()==1,"Photo selection changed")
    local tool=Develop.selectedTool()
    if s.creating then return observe(s,tool) end
    assert(tool==s.tool and activeMask(tool)==s.mask,"Tool or mask changed")
end
function Studio.poll()
    if _G.huefletchStudio and not Tasks.pcall(guard,_G.huefletchStudio) then _G.huefletchStudio=nil end
end
-- A layout asks for a small, explicit set of controls. The client cannot
-- widen the selection's scope by changing a parameter name during an edit.
local basicIds={Exposure=true,Contrast=true,Highlights=true,Shadows=true}
local tone={Exposure=true,Contrast=true,Highlights=true,Shadows=true,Whites=true,
    Blacks=true,Texture=true,Clarity=true,Dehaze=true,Saturation=true}
local extra={Tint=true,Vibrance=true,ParametricHighlights=true,ParametricLights=true,
    ParametricDarks=true,ParametricShadows=true}
-- Only the grading and HSL axes exposed by the native color groups.
extra.ColorGradeBlending=true
extra.SplitToningBalance=true
for _,ids in pairs(ranges) do
    for _,id in ipairs(ids) do extra[id]=true end
end
for channel in pairs(channels) do
    for axis,prefix in pairs(mixer) do
        if axis~="Mono" then extra[prefix..channel]=true end
    end
end

local function panelControls(s,r)
    local workspace=({masking="Masking",crop="Crop",dust="Remove"})[s.tool] or "Develop"
    assert(r.workspace==workspace and workspace~="Remove","Workspace changed")
    assert(Json.isArray(r.controls) and ((s.panelTool and #r.controls<=3)
        or (not s.panelTool and #r.controls>=1 and #r.controls<=6)),"Invalid layout size")
    local result={}
    for _,id in ipairs(r.controls) do
        assert(type(id)=="string" and not result[id],"Invalid or duplicate slider")
        local allowed
        if workspace=="Masking" then
            allowed=tone[id:match("^local_(.+)$")]
        elseif workspace=="Crop" then
            allowed=tone[id] or id=="straightenAngle"
        else allowed=tone[id] or extra[id] end
        assert(allowed and Catalog.get("develop",id),"Slider outside workspace")
        result[id]=true
    end
    return result
end

local serial=0
local function arm(r)
    _G.huefletchStudio=nil
    local group=r.group
    assert(ranges[group] or mixer[group] or actions[group],"Unknown control")
    local module=group=="Filters" and "library" or "develop"
    assert(View.getCurrentModuleName()==module,"Switch to "..module.." first")
    local c=App.activeCatalog()
    serial=serial+1
    local s={group=group,module=module,catalog=c,seq=0,expiry=Date.currentTime()+60,
        ticket=string.format("%.6f-%d",Date.currentTime(),serial)}
    if module=="library" then s.source=require("Filters").source(c) end
    if module=="develop" then
        s.photo=c:getTargetPhoto()
        assert(s.photo and s.photo.localIdentifier and #c:getTargetPhotos()==1,"Select just one photo")
        s.photoID=s.photo.localIdentifier
        s.tool=Develop.selectedTool()
        assert(s.tool~="","Tool identification unavailable")
        if group=="Panel" then
            assert(r.panelTool==nil or (r.panelTool=="preset" and r.workspace=="Develop")
                or (r.panelTool=="compose" and r.workspace=="Crop"),"Tool outside workspace")
            s.workspace=r.workspace
            s.panelTool=r.panelTool
            s.controls=panelControls(s,r)
            s.mask=activeMask(s.tool)
        elseif group=="Recipe" and r.newTool then
            local commands=require "Commands"
            assert(commands.validate("createMask",r.newTool),"Unknown mask tool")
            assert(D.getSelectedMask and D.getAllMasks,"Create the mask in Lightroom, then link it")
            s.before={}
            local masks=D.getAllMasks()
            assert(type(masks)=="table","Cannot inspect existing masks")
            for k,v in pairs(masks) do
                if type(k)=="string" then s.before[k]=true end
                if type(v)=="table" and type(v.id)=="string" then s.before[v.id]=true end
            end
            if s.tool=="masking" then
                local old=D.getSelectedMask()
                if old then s.before[old]=true end
            end
            s.creating=true
            _G.huefletchStudio=s
            guard(s)
            local ok,reason=commands.run("createMask",r.newTool)
            assert(ok,reason)
            assert(s==_G.huefletchStudio,"Mask operation cancelled")
        elseif group=="Recipe" then
            assert(s.tool=="masking","Select the finished mask first")
            s.mask=activeMask(s.tool)
        else assert(s.tool~="masking","Close Masking for global edits") end
        if group=="Mono" then
            assert(s.photo:getDevelopSettings().ConvertToGrayscale==true,"Convert the photo to B&W in Lightroom first")
        end
    end
    Develop.clearRecent()
    _G.huefletchStudio=s
    guard(s)
    return "HF5/"..s.ticket
end
local function bounded(n,limit)
    assert(Json.isFinite(n) and math.abs(n)<=limit,"Invalid or excessive movement")
    return n
end
local function adjust(s,ids,deltas)
    local entries={}
    for i,id in ipairs(ids) do
        local entry=assert(Catalog.get("develop",id),"Unknown control")
        assert(Catalog.isLocal(id)==(s.mask~=nil),"Invalid local scope")
        bounded(deltas[i],entry.maxDelta)
        local lo,hi=D.getRange(id)
        assert(Json.isFinite(D.getValue(id)) and Json.isFinite(lo) and Json.isFinite(hi) and hi>lo,"Unavailable "..id)
        entries[i]=entry
    end
    local values={}
    for i,id in ipairs(ids) do
        guard(s)
        local value=D.getValue(id)
        if deltas[i]~=0 then
            local ok,why,result=Develop.adjust(entries[i],deltas[i])
            assert(ok,why)
            s.written[#s.written+1]=id
            if result then value=result.value end
        end
        values[i]=string.format("%.2f",value)
    end
    return table.concat(values,"  /  ")
end
local function recipe(s,r)
    if s.creating then
        assert(r.confirmed==true and s.candidate and Date.currentTime()-s.firstSeen>=0.3,
            "Finish the mask, then link the selected mask manually")
        s.mask=s.candidate
        s.tool="masking"
        s.creating=false
        guard(s)
    end
    assert(s.mask and type(r.values)=="table" and not Json.isArray(r.values),"No local values")
    local list,readback={},{}
    for id,value in pairs(r.values) do
        assert(Catalog.isLocal(id) and Catalog.get("develop",id),"Local controls only")
        local a,b=D.getRange(id)
        local old=D.getValue(id)
        assert(Json.isFinite(old) and Json.isFinite(a) and Json.isFinite(b) and Json.isFinite(value)
            and (r.mode=="Add" or r.mode=="Replace"),"Unsupported local setting")
        readback[id]=old
        local v=r.capture and old or (r.mode=="Add" and old+value or value)
        assert(v>=a and v<=b,"Outside range for "..id)
        list[#list+1]={id=id,value=v}
    end
    assert(#list>0 and #list<=18,"Choose local settings")
    if r.capture then
        guard(s)
        local encoded=Json.encode(readback)
        assert(#encoded<=960,"Capture fewer controls")
        return "Values/"..encoded
    end
    table.sort(list,function(a,b) return a.id<b.id end)
    for _,entry in ipairs(list) do
        guard(s)
        D.setValue(entry.id,entry.value)
        s.written[#s.written+1]=entry.id
    end
    for attempt=1,13 do
        guard(s)
        local matches=true
        for _,entry in ipairs(list) do
            if math.abs(D.getValue(entry.id)-entry.value)>0.0001 then matches=false end
        end
        if matches then break end
        assert(attempt<13,"Local edit readback differs. Inspect the mask.")
        Tasks.sleep(.025)
    end
    _G.huefletchStudio=nil
    return "Applied "..#list.." local edits"
end
local function applyPreset(s,r)
    local preset=assert(App.developPresetByUuid(r.preset),"Missing preset. Refresh and select a replacement.")
    local applied=false
    s.catalog:withWriteAccessDo("Huefletch preset",function()
        guard(s)
        s.photo:applyDevelopPreset(preset,_PLUGIN)
        applied=true
    end,{timeout=3})
    assert(applied,"Preset not confirmed")
    s.preset=r.preset
end

-- Amount may be absent even after a successful preset application.
local function amountReading(s)
    if not s.amountUntil or Date.currentTime()>=s.amountUntil then return nil end
    local ok,result=Tasks.pcall(function()
        local value=D.getValue("PresetAmount")
        local lo,hi=D.getRange("PresetAmount")
        if Json.isFinite(value) and Json.isFinite(lo) and Json.isFinite(hi)
            and lo<hi and value>=lo and value<=hi then
            return {value=value,minimum=lo,maximum=hi}
        end
    end)
    if ok then return result end
end

-- The view switch retains the original ticket and never renews it.
local comparisons={viewDevelopLoupe=true,viewDevelopBefore=true,
    viewDevelopBeforeAfterHoriz=true,viewDevelopBeforeAfterVert=true}
local function compareView(s,r)
    assert(s.workspace=="Develop" and comparisons[r.command],"Invalid Develop view")
    local spec=require("StudioActions")[r.command]
    assert(spec and spec[1]=="view" and View.showView,"Comparison unavailable")
    guard(s)
    View.showView(spec[2])
    return "HFView/"..r.command
end

local function panelTool(s,r)
    if s.panelTool=="preset" then
        assert(type(r.preset)=="string" and #r.preset<=64 and r.preset:match("^[%w%-]+$"),"Invalid preset")
        if r.action=="apply" then
            assert(s.preset~=r.preset,"Preset already applied")
            applyPreset(s,r)
            s.written[1]="preset"
            guard(s)
            s.amountUntil=Date.currentTime()+12
            return "HFPreset/"..s.preset
        end
        assert(r.action=="amount" and r.confirmed==true and s.preset==r.preset,"Check the active preset first")
        local current=assert(amountReading(s),"Amount unavailable or expired")
        assert(r.previous==current.value or (Json.isFinite(r.previous) and math.abs(r.previous-current.value)<0.000001),
            "Amount changed in Lightroom")
        local ok,why=Develop.setBasic(Catalog.get("develop","PresetAmount"),r.value,function()
            guard(s)
            assert(Date.currentTime()<s.amountUntil,"Amount expired")
        end)
        assert(ok,why)
        s.amountUntil=Date.currentTime()+12
        return "HFAmount/"..s.preset
    end
    assert(s.panelTool=="compose" and s.tool=="crop" and r.action=="frame","Wrong composition tool")
    local handles={Pan=true,Zoom=true,Center=true,Original=true,Reset=true,
        ["1:1"]=true,["4:5"]=true,["4:3"]=true,["5:7"]=true,["2:3"]=true,["16:9"]=true}
    assert(handles[r.handle],"Unknown frame control")
    bounded(r.x,10)
    bounded(r.y,10)
    return "HFFrame/"..require("Crop").apply(s,r,function() guard(s) end)
end

-- Reading never arms a new selection or applies a zero adjustment.
local function basicSnapshot(s)
    local values={}
    for id in pairs(s.controls or basicIds) do
        local value=D.getValue(id)
        local lo,hi=D.getRange(id)
        assert(Json.isFinite(value) and Json.isFinite(lo) and Json.isFinite(hi)
            and lo<hi and value>=lo and value<=hi,"Unavailable "..id)
        values[id]={value=value,minimum=lo,maximum=hi}
    end
    guard(s)
    if s.panelTool=="preset" then
        values.PresetAmount=amountReading(s)
        guard(s)
    end
    return "HFBasic/"..Json.encode(values)
end

local function basicEdit(s,r)
    assert((s.controls or basicIds)[r.choice],"Control outside linked layout")
    local entry=assert(Catalog.get("develop",r.choice))
    local function validate() guard(s) end
    local ok,message,details
    if r.action=="exact" then
        assert(s.group=="Panel" and Json.isFinite(r.previous),"Missing original value")
        ok,message,details=Develop.setBasic(entry,r.value,validate,r.previous)
    elseif r.action=="set" then
        ok,message,details=Develop.setBasic(entry,r.value,validate)
    elseif r.action=="step" then
        ok,message,details=Develop.adjust(entry,bounded(r.value,entry.maxDelta),validate)
    elseif r.action=="reset" then
        ok,message,details=Develop.reset(entry,validate)
    else error("Unknown Basic edit") end
    assert(ok,message)
    return message or "Adjusted",details
end

local function apply(s,r)
    local g=s.group
    if g=="Basic" or g=="Panel" then return basicEdit(s,r) end
    if g=="Filters" then return require("Filters").apply(s.catalog,r.choice,r.filterName) end
    if g=="Recipe" then return recipe(s,r) end
    if g=="Remove" then
        assert(D.goToRemove and D.setRemovePanelPreferences,"Remove requires Lightroom 14.1+")
        local options={Heal="heal",Clone="clone",Remove="heal_patchmatch",Objects="heal_patchmatch",Generative="heal_patchmatch"}
        local kind=assert(options[r.choice],"Unknown removal mode")
        D.goToRemove(kind)
        if r.choice=="Objects" or r.choice=="Generative" then
            assert(s.catalog:getTargetPhoto().localIdentifier==s.photoID and Develop.selectedTool()=="dust","Open Remove first")
            local ok,err=D.setRemovePanelPreferences({detectObjects=r.choice=="Objects",useGenerativeAI=r.choice=="Generative"})
            assert(ok,err or "Remove unavailable")
        end
        _G.huefletchStudio=nil
        return "Tool opened. Finish in Lightroom."
    end
    if g=="Preset" and r.preset then
        assert(not s.preset and type(r.preset)=="string" and r.preset:match("^[%w%-]+$"),"Invalid preset")
        applyPreset(s,r)
        s.expiry=Date.currentTime()+12
        return "Applied. Scroll for Amount if available."
    end
    local x,y,z=bounded(r.x,20),bounded(r.y,20),bounded(r.z,20)
    if ranges[g] then
        if r.reset then
            assert(D.resetToDefault,"Reset unavailable")
            for _,id in ipairs(ranges[g]) do
                guard(s)
                D.resetToDefault(id)
                s.written[#s.written+1]=id
            end
            return "Reset "..g
        end
        return adjust(s,ranges[g],{x,y,z})
    end
    if g=="Sliders" then
        local id=r.choice
        local entry=assert(Catalog.get("develop",id),"Invalid slider")
        assert(not Catalog.isLocal(id) and not entry.special and not id:find("^huefletch%.")
            and not id:find("^Crop") and id~="PresetAmount","Use the dedicated panel")
        if r.reset then guard(s) D.resetToDefault(id) return "Slider reset" end
        return adjust(s,{id},{z})
    end
    if mixer[g] then
        assert(channels[r.choice],"Select a channel")
        if g=="Mono" then assert(s.photo:getDevelopSettings().ConvertToGrayscale==true,"B&W no longer active") end
        if r.reset then guard(s) D.resetToDefault(mixer[g]..r.choice) return "Reset "..r.choice end
        return r.choice.."  "..adjust(s,{mixer[g]..r.choice},{z})
    end
    if g=="Preset" then
        assert(s.preset and r.confirmed==true and r.presetID==s.preset,
            "Verify active preset and Amount in Lightroom first")
        s.expiry=Date.currentTime()+12
        return "Amount  "..adjust(s,{"PresetAmount"},{z})
    end
    if g=="Crop" then
        if r.handle=="Rotate" then return "Angle  "..adjust(s,{"straightenAngle"},{z/10}) end
        return require("Crop").apply(s,r,function() guard(s) end)
    end
    error("Unsupported operation")
end
-- Direct Dial Keys use the same scope checks as the panel. Every axis packet
-- names the active gesture and must immediately follow its predecessor.
local function dial(r)
    local ids=assert(ranges[r.group],"Unknown grading range")
    local axis=assert(({x=1,y=2,z=3})[r.axis],"Invalid axis")
    local entry=assert(Catalog.get("develop",ids[axis]))
    local single=r.phase=="nudge" or r.phase=="reset"
    if r.phase=="begin" or single then
        if not single then
            assert(type(r.gesture)=="string" and #r.gesture==36 and r.seq==1,"Invalid gesture")
        end
        arm(r)
        local s=_G.huefletchStudio
        s.gesture=r.gesture
        s.seq=r.seq
        if not single then return "Grading "..r.group end
        guard(s)
        _G.huefletchStudio=nil
        if r.phase=="reset" then
            assert(D.resetToDefault,"Reset unavailable")
            for _,id in ipairs(ids) do
                assert(s.catalog:getTargetPhoto().localIdentifier==s.photoID and Develop.selectedTool()==s.tool
                    and View.getCurrentModuleName()=="develop" and App.activeCatalog()==s.catalog
                    and #s.catalog:getTargetPhotos()==1,"Target changed during reset")
                D.resetToDefault(id)
            end
            return "Reset "..r.group
        end
    else
        local s=_G.huefletchStudio
        guard(s)
        assert(s.gesture and s.gesture==r.gesture and s.group==r.group and r.seq==s.seq+1,"Gesture interrupted")
        s.seq=r.seq
        s.expiry=Date.currentTime()+60
        if r.phase=="end" then _G.huefletchStudio=nil;return "Grading finished" end
        assert(r.phase=="step","Invalid gesture phase")
    end
    local ok,msg,details=Develop.adjust(entry,bounded(r.delta,entry.maxDelta))
    assert(ok,msg)
    return msg or entry.id,details
end

-- Probe exposed APIs without changing the selection, preferences or photo.
local function diagnostics()
    local c=App.activeCatalog()
    local module=View.getCurrentModuleName()
    local text={"Protocol 5",module,"Filters "..(c.getCurrentViewFilter and c.setViewFilter and "yes" or "no")}
    if module=="develop" and c:getTargetPhoto() then
        local function available(id)
            local ok,v=Tasks.pcall(function()
                local lo,hi=D.getRange(id)
                return Json.isFinite(lo) and Json.isFinite(hi) and hi>lo and Json.isFinite(D.getValue(id))
            end)
            return ok and v
        end
        local count=0
        for _,group in pairs(ranges) do
            for _,id in ipairs(group) do if available(id) then count=count+1 end end
        end
        text[#text+1]="Grading "..count.."/12"
        text[#text+1]="Crop "..(available("CropLeft") and available("CropTop") and available("CropRight") and available("CropBottom") and "yes" or "no")
        text[#text+1]="Amount "..(available("PresetAmount") and "yes" or "no")
        text[#text+1]="Mask ID API "..(D.getSelectedMask and "yes" or "no")
        text[#text+1]="Remove API "..(D.goToRemove and D.setRemovePanelPreferences and "yes" or "no")
    else text[#text+1]="Select a photo in Develop to check controls" end
    return table.concat(text," / ")
end

-- Recheck button scope on the serial worker. A click can have been in
-- transit while Lightroom left the tool shown by the companion.
local panelActions={
    Develop={viewDevelopBefore=true,viewDevelopLoupe=true,viewDevelopBeforeAfterHoriz=true,
        viewDevelopBeforeAfterVert=true,viewZoomIn=true,viewZoomOut=true,viewZoomToOneToOne=true},
    Masking={toggleMaskOverlay=true,viewZoomIn=true,viewZoomOut=true,viewZoomToOneToOne=true},
    Library={previousPhoto=true,nextPhoto=true,flagPick=true,flagRemove=true,flagReject=true,
        rating=true,colorLabel=true,viewGrid=true,viewLoupe=true,viewCompare=true},
    Crop={cropOriginal=true,cropReset=true,crop1by1=true,crop4by5=true,crop4by3=true,
        crop5by7=true,crop2by3=true,crop16by9=true},
    Remove={removeModeHeal=true,removeModeClone=true,removeModeRemove=true,
        removeModeObjects=true,removeModeGenerative=true,viewZoomIn=true,viewZoomOut=true,viewZoomToOneToOne=true}
}

local function panelAction(r)
    local module=View.getCurrentModuleName()
    local area=module=="library" and "Library" or module=="develop"
        and ({dust="Remove",crop="Crop",masking="Masking",loupe="Develop",redeye="Develop",upright="Develop"})[Develop.selectedTool()]
    assert(area and area==r.workspace and panelActions[area][r.command],"Workspace changed or action unavailable")
    local commands=require "Commands"
    assert(commands.validate(r.command,r.argument))
    _G.huefletchStudio=nil
    local ok,message=commands.run(r.command,r.argument)
    assert(ok,message)
    return message or "Done"
end

function Studio.run(text)
    local r=Json.decode(text)
    local s=_G.huefletchStudio
    if s then s.written={} end
    local ok,result,details=Tasks.pcall(function()
        assert(type(r)=="table","Invalid studio message")
        if r.op=="panelAction" then return panelAction(r) end
        if r.op=="dial" then return dial(r) end
        if r.op=="arm" and r.group=="Diagnostics" then
            _G.huefletchStudio=nil
            return diagnostics()
        end
        if r.op=="arm" then return arm(r) end
        guard(s)
        assert(r.ticket==s.ticket and r.seq==s.seq+1,"Expired or duplicate operation")
        s.seq=r.seq
        s.written={}
        if r.op=="end" then _G.huefletchStudio=nil return "Disconnected" end
        -- Preserve the original ticket, photo, tool and expiry on a channel change.
        if r.op=="reselect" and s.group=="Panel" and r.workspace=="Develop" then
            s.controls=panelControls(s,r)
            return basicSnapshot(s)
        end
        if r.op=="read" and (s.group=="Basic" or s.group=="Panel") then
            return basicSnapshot(s)
        end
        if r.op=="panelView" and s.group=="Panel" then return compareView(s,r) end
        if r.op=="panelTool" and s.group=="Panel" then
            local result=panelTool(s,r)
            s.expiry=Date.currentTime()+60
            return result
        end
        assert(r.op=="edit","Unknown operation")
        s.amountUntil=nil
        s.expiry=Date.currentTime()+60
        return apply(s,r)
    end)
    if not ok then
        _G.huefletchStudio=nil
        local prefix=s and s.written and #s.written>0 and ("Changed "..table.concat(s.written,", ")..". ") or ""
        return false,prefix..tostring(result):gsub("^.-:%d+: ","")
    end
    return true,result,details
end
function Studio.shortcut(spec)
    local operation,value=spec[1],spec[2]
    local module=View.getCurrentModuleName()
    local c=App.activeCatalog()
    if operation=="filter" then
        assert(module=="library","Switch to Library")
        return true,require("Filters").apply(c,value)
    end
    if operation=="view" then
        assert(View.showView,"This view is unavailable")
        View.showView(value)
        return true,value
    end
    if operation=="display" then
        assert(type(View[value])=="function","This view is unavailable")
        View[value]()
        return true,value
    end
    local photo=c:getTargetPhoto()
    assert((module=="library" or module=="develop") and photo and #c:getTargetPhotos()==1,"Select one photo")
    if operation=="copy" then
        local copies=c:createVirtualCopies()
        assert(copies and #copies==1,"Virtual copy not confirmed")
        return true,"Virtual copy created"
    end
    if module=="develop" then
        local tool=Develop.selectedTool()
        assert(tool~="" and tool~="masking","Leave Masking first")
    end
    if operation=="wb" then
        assert(photo.quickDevelopSetWhiteBalance,"White balance unavailable")
        local done=false
        c:withWriteAccessDo("Huefletch white balance",function()
            assert(App.activeCatalog()==c and c:getTargetPhoto().localIdentifier==photo.localIdentifier
                and #c:getTargetPhotos()==1 and View.getCurrentModuleName()==module,"Selection changed")
            photo:quickDevelopSetWhiteBalance(value)
            done=true
        end,{timeout=3})
        assert(done,"Catalog busy")
        return true,"White balance · "..value
    end
    assert(module=="develop","Switch to Develop")
    if operation=="toggle" then
        local current=D.getValue(value)
        assert(current==0 or current==1,"This switch is unavailable")
        D.setValue(value,1-current)
        return true,value
    end
    if operation=="ratio" or operation=="remove" then
        arm({group=operation=="ratio" and "Crop" or "Remove"})
        local s=_G.huefletchStudio
        s.written={}
        local ok,result=Tasks.pcall(apply,s,{handle=value,choice=value,x=0,y=0,z=0})
        _G.huefletchStudio=nil
        return ok,tostring(result)
    end
    return false,"Unsupported action"
end

return Studio
