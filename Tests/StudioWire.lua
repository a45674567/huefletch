-- Extra SDK fixtures for the Rust Studio integration test. The pipe driver
-- changes the simulated selection between requests, outside the SDK adapter.
dofile("Tests/PanelWire.lua")
local app,view,d=import("LrApplication"),import("LrApplicationView"),import("LrDevelopController")
local catalog=app.activeCatalog()
local module,tool,mask,source="develop","loupe","one","roll A"
local filter={filtersActive=false,columnBrowserDesc={{column="lens",values={"50mm"}}}}
local active
view.getCurrentModuleName=function() return module end
d.getSelectedTool=function() return tool end
d.getSelectedMask=function() return mask end
catalog.getActiveSources=function() return {source} end
catalog.getCurrentViewFilter=function() return filter,active end
catalog.setViewFilter=function(_,f)
    if f=="travel-id" then active="Travel"; filter={filtersActive=true,pick="flagged"}
    else filter=f; active=nil end
    return true
end
app.viewFilterPresets=function() return {Travel="travel-id"} end
app.developPresetFolders=function()
    return {{getName=function() return "Test" end,getDevelopPresets=function() return {
        {getName=function() return "Warm" end,getUuid=function() return "preset-1" end}
    } end}}
end
local photo=catalog:getTargetPhoto()
photo.applyDevelopPreset=function() d.setValue("PresetAmount",50) end
photo.getDevelopSettings=function() return {ConvertToGrayscale=true} end
for k,v in pairs({local_Exposure=0.1,GrayMixerBlue=1,CropLeft=.2,CropRight=.8,CropTop=.2,CropBottom=.8,straightenAngle=0}) do d.setValue(k,v) end
local quick={}
catalog.withWriteAccessDo=function(_,_,apply) apply() end
photo.applyDevelopSettings=function(_,settings) quick=settings end
local function change(key)
    if key=="mask" then tool="masking"
    elseif key=="other mask" then mask="two"
    elseif key=="library" then module="library"
    elseif key=="verify quick" then assert(quick.Exposure2012==0.1 or quick.Exposure==0.1)
    elseif key=="crop" then module="develop";tool="crop"
    elseif key=="other source" then source="roll B"
    elseif key=="verify filter" then assert(filter.minRating==4 and filter.columnBrowserDesc[1].values[1]=="50mm")
    elseif key=="verify restore" then assert(filter.minRating==nil and filter.filtersActive==false)
    elseif key=="verify zoom" then assert(d.getValue("CropLeft")>.2 and d.getValue("CropRight")<.8)
    elseif key=="verify mask" then assert(math.abs(d.getValue("local_Exposure")-.4)<.00001)
    else error("Unexpected fixture state") end
end
local B,A=require("SocketBridge"),require("Actions")
for line in io.lines() do
    if line:sub(1,1)=="!" then change(line:sub(2))
    else
        local req=assert(B.parseRequest(line))
        assert(A.validate(req))
        local ok,msg,details,result=A.run(req)
        io.write(result and B.encodeResult(req.id,result) or B.encodeAck(req.id,ok,msg,details))
        io.flush()
    end
end
