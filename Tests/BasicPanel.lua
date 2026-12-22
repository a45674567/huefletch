-- Run from the repository root with Lua 5.1 or later. No Adobe installation required.
package.path="Lightroom/Huefletch.lrplugin/?.lua;"..package.path
local module,stars="develop",0
local time,tool,selected,writes=1,"loupe",1,0
local photo={localIdentifier=1}
local catalog={getTargetPhoto=function() return photo end,getTargetPhotos=function()
    return selected==1 and {photo} or {photo,photo}
end}
local values={Exposure=0.1,Contrast=10,Highlights=-50,Shadows=20}
local changeDuringRead=false
local mask="mask-1"
local sdk={
    LrApplication={activeCatalog=function() return catalog end},
    LrApplicationView={getCurrentModuleName=function() return module end},
    LrLocalization={},LrUndo={},LrSelection={setRating=function(n) stars=n end},
    LrDate={currentTime=function() return time end},LrTasks={pcall=pcall},
    LrDevelopController={
        getSelectedMask=function() return mask end,
        getSelectedTool=function() return tool end,
        getValue=function(id) return values[id] end,
        getRange=function(id)
            if changeDuringRead then photo={localIdentifier=2} end
            if id=="Exposure" then return -5,5 end
            return -100,100
        end,
        setValue=function(id,v) writes=writes+1;values[id]=v end,
        resetToDefault=function(id) writes=writes+1;values[id]=0 end
    }
}
function import(k) return assert(sdk[k],k) end
local Studio,Json=require "Studio",require "Json"
local ticket,seq
local function link()
    local ok,msg=Studio.run(Json.encode({op="arm",group="Basic"}))
    assert(ok and msg:sub(1,4)=="HF5/",msg)
    ticket=msg:sub(5)
    seq=0
end
local function send(op,choice,action,value)
    seq=seq+1
    return Studio.run(Json.encode({op=op,ticket=ticket,seq=seq,choice=choice,action=action,value=value}))
end
local function read()
    local ok,msg=send("read")
    assert(ok and msg:sub(1,8)=="HFBasic/" and #msg<1024,msg)
    return Json.decode(msg:sub(9))
end
link()
local current=read()
assert(current.Exposure.minimum==-5 and current.Highlights.value==-50 and writes==0)
values.Contrast=21
assert(read().Contrast.value==21 and writes==0)
local ok,_,detail=send("edit","Exposure","set",0.45)
assert(ok and detail.value==0.45 and detail.unit=="EV")
assert(send("edit","Exposure","step",0.05))
assert(read().Exposure.value==0.5)
assert(send("edit","Highlights","reset"))
assert(read().Highlights.value==0 and writes==3)
seq=seq-1
assert(not send("edit","Exposure","set",0))
for _,case in ipairs({{"Exposure","set",7},{"Exposure","step",2},{"Whites","set",0},{"Shadows","bad",0}}) do
    link()
    assert(not send("edit",case[1],case[2],case[3]))
end
link()
selected=2
assert(not send("edit","Exposure","step",0.1))
selected=1
link()
tool="masking"
assert(not send("edit","Contrast","set",5))
tool="loupe"
link()
time=62
assert(not send("edit","Exposure","set",0))
link()
changeDuringRead=true
assert(not send("edit","Contrast","set",1))
changeDuringRead=false
link()
photo={localIdentifier=3}
assert(not send("edit","Contrast","reset"))
assert(writes==3)
local function panel(workspace,controls)
    local ok,msg=Studio.run(Json.encode({op="arm", group="Panel", workspace=workspace,
                                        controls=Json.array(controls)}))
    if ok then ticket=msg:sub(5);seq=0 end
    return ok
end
values.Vibrance=22
assert(panel("Develop",{"Vibrance","Exposure"}))
local custom=read()
assert(custom.Vibrance.value==22 and custom.Contrast==nil)
assert(not send("edit","Contrast","set",0))
assert(not panel("Develop",{}))
assert(not panel("Develop",{"Exposure","Exposure"}))
assert(not panel("Develop",{"Exposure","Vibrance","Highlights","Shadows","Contrast","Whites","Blacks"}))
assert(not panel("Develop",{"local_Exposure"}))
assert(not panel("Develop",{"straightenAngle"}))
tool="crop"
assert(not panel("Develop",{"Exposure"}))
values.straightenAngle=0
assert(panel("Crop",{"straightenAngle"}))
assert(read().straightenAngle.value==0)
tool="masking"
assert(not panel("Masking",{"Exposure"}))
values.local_Exposure=0
assert(panel("Masking",{"local_Exposure"}))
assert(read().local_Exposure.value==0)
assert(send("edit","local_Exposure","set",0.2))
mask="mask-2"
assert(not send("edit","local_Exposure","step",0.1))
assert(values.local_Exposure==0.2 and writes==4)
mask=nil
assert(not panel("Masking",{"local_Exposure"}))
tool="dust"
assert(not panel("Remove",{"Exposure"}))
tool="loupe"
-- Channel browsing must retain the original selection, ticket and expiry.
local function reselect(ids)
    seq=seq+1
    return Studio.run(Json.encode({op="reselect",workspace="Develop",ticket=ticket,
        seq=seq,controls=Json.array(ids)}))
end
local before=writes
local grades={
    {"SplitToningShadowHue","SplitToningShadowSaturation","ColorGradeShadowLum"},
    {"ColorGradeMidtoneHue","ColorGradeMidtoneSat","ColorGradeMidtoneLum"},
    {"SplitToningHighlightHue","SplitToningHighlightSaturation","ColorGradeHighlightLum"},
    {"ColorGradeGlobalHue","ColorGradeGlobalSat","ColorGradeGlobalLum"}
}
assert(panel("Develop",{"Exposure"}))
for _,color in ipairs({"Red","Orange","Yellow","Green","Aqua","Blue","Purple","Magenta"}) do
    for _,grade in ipairs(grades) do
        local ids={"HueAdjustment"..color,"SaturationAdjustment"..color,"LuminanceAdjustment"..color,
                   grade[1],grade[2],grade[3]}
        for _,id in ipairs(ids) do values[id]=0 end
        local accepted,message=reselect(ids)
        assert(accepted and #message<1024,message)
        local snapshot=Json.decode(message:sub(9))
        for _,id in ipairs(ids) do assert(snapshot[id].value==0) end
    end
end
assert(writes==before)
assert(not send("edit","HueAdjustmentRed","set",1))
assert(panel("Develop",{"HueAdjustmentRed"}))
assert(send("edit","HueAdjustmentRed","set",3))
assert(values.HueAdjustmentRed==3)
assert(not reselect({"local_Exposure"}))
assert(panel("Develop",grades[1]))
assert(send("edit",grades[1][1],"set",20))
photo={localIdentifier=4}
assert(not send("edit",grades[1][2],"set",75))
assert(values[grades[1][2]]==0)
assert(panel("Develop",grades[1]))
photo={localIdentifier=5}
assert(not reselect(grades[2]))
assert(panel("Develop",grades[1]))
time=time+59
assert(reselect(grades[2]))
time=time+2
assert(not reselect(grades[3]))
assert(writes==before+2)
print("32 color combinations, read-only switching, stale axes, mid-wheel selection and expiry passed")
local function linkTool(space,feature)
    local ok,msg=Studio.run(Json.encode({op="arm",group="Panel",workspace=space,panelTool=feature,
                                       controls=Json.array({})}))
    if ok then ticket=msg:sub(5);seq=0 end
    return ok
end
local function action(fields)
    seq=seq+1
    fields.op="panelTool";fields.ticket=ticket;fields.seq=seq
    return Studio.run(Json.encode(fields))
end
local applications=0
local changeDuringLock=false
sdk.LrApplication.developPresetByUuid=function(id) if id=="preset-1" then return {} end end
photo.applyDevelopPreset=function() applications=applications+1 end
catalog.withWriteAccessDo=function(_,_,callback)
    if changeDuringLock then selected=2 end
    callback()
end
local apply={action="apply",preset="preset-1"}
assert(not linkTool("Develop","compose"))
assert(linkTool("Develop","preset"))
for i=1,100 do assert(next(read())==nil) end
assert(applications==0)
assert(action(apply))
assert(read().PresetAmount==nil)
assert(not action(apply) and applications==1)
assert(linkTool("Develop","preset"))
assert(not action({action="apply",preset="missing"}))
assert(linkTool("Develop","preset"))
changeDuringLock=true
assert(not action(apply) and applications==1)
changeDuringLock=false
selected=1
values.PresetAmount=50
local amount={action="amount",preset="preset-1",previous=50,value=60,confirmed=true}
for _,bad in ipairs({"unconfirmed","changed","expired","wrong","range"}) do
    assert(linkTool("Develop","preset") and action(apply))
    assert(read().PresetAmount.value==50)
    local copy=Json.decode(Json.encode(amount))
    if bad=="unconfirmed" then copy.confirmed=false end
    if bad=="changed" then copy.previous=49 end
    if bad=="expired" then time=time+13 end
    if bad=="wrong" then copy.preset="preset-2" end
    if bad=="range" then copy.value=101 end
    assert(not action(copy) and values.PresetAmount==50)
end
assert(linkTool("Develop","preset") and action(apply))
assert(action(amount) and values.PresetAmount==60)
tool="crop"
values.straightenAngle=0
values.CropLeft,values.CropTop,values.CropRight,values.CropBottom=0,0,1,1
assert(linkTool("Crop","compose"))
local function frame(h,x,y) return action({action="frame",handle=h,x=x,y=y}) end
assert(frame("Zoom",0,10))
assert(frame("Pan",5,5))
assert(math.abs(values.CropLeft-.1)<1e-8)
assert(frame("Center",0,0))
assert(math.abs(values.CropLeft-.05)<1e-8 and math.abs(values.CropTop-.05)<1e-8)
assert(not frame("Pan",11,0))
assert(linkTool("Crop","compose"))
values.straightenAngle=1
assert(not frame("Zoom",0,5))
values.straightenAngle=0
assert(linkTool("Crop","compose"))
tool="loupe"
assert(not frame("Zoom",0,5))
print("Preset application, Amount checks, crop scale, pan, centering and tool changes passed")
-- View operations never edit settings, and they retain the same guarded link.
local shown={}
sdk.LrApplicationView.showView=function(name) shown[#shown+1]=name end
local function compare(name)
    seq=seq+1
    return Studio.run(Json.encode({op="panelView",ticket=ticket,seq=seq,command=name}))
end
local curve={"ParametricShadows","ParametricDarks","ParametricLights","ParametricHighlights"}
for _,id in ipairs(curve) do values[id]=0 end
local start=writes
assert(panel("Develop",curve))
for _,command in ipairs({"viewDevelopBefore","viewDevelopLoupe","viewDevelopBeforeAfterHoriz","viewDevelopBeforeAfterVert"}) do
    local accepted,reply=compare(command)
    assert(accepted and reply=="HFView/"..command)
end
assert(table.concat(shown,",")=="develop_before,develop_loupe,develop_before_after_horiz,develop_before_after_vert")
assert(writes==start)
local function exact(id,previous,value)
    seq=seq+1
    return Studio.run(Json.encode({op="edit",action="exact",choice=id,ticket=ticket,seq=seq,previous=previous,value=value}))
end
for i,id in ipairs(curve) do
    assert(exact(id,0,10*i))
    assert(read()[id].value==10*i)
end
assert(writes==start+4)
assert(not compare("resetAll"))
assert(panel("Develop",curve))
assert(not exact(curve[1],0,20))
assert(panel("Develop",curve))
assert(not exact(curve[2],20,101))
assert(panel("Develop",curve))
assert(not exact("Exposure",values.Exposure,0))
assert(panel("Develop",curve))
assert(not exact(curve[1],nil,10))
assert(panel("Develop",curve))
photo={localIdentifier=6}
assert(not exact(curve[1],10,20))
assert(panel("Develop",curve))
tool="crop"
assert(not compare("viewDevelopBefore"))
assert(panel("Crop",{"straightenAngle"}))
assert(not compare("viewDevelopLoupe"))
tool="loupe"
assert(writes==start+4 and #shown==4)
print("Four comparison views, guarded curve writes and stale numeric drafts passed")
local overlays=0
sdk.LrDevelopController.toggleOverlay=function() overlays=overlays+1 end
local overlay=Json.encode({op="panelAction",workspace="Masking",command="toggleMaskOverlay"})
local beforeView=Json.encode({op="panelAction",workspace="Develop",command="viewDevelopBefore"})
assert(Studio.run(beforeView) and shown[5]=="develop_before")
assert(not Studio.run(overlay))
tool="masking"
assert(Studio.run(overlay) and overlays==1)
assert(not Studio.run(beforeView))
tool="crop"
assert(not Studio.run(overlay) and overlays==1)
assert(not Studio.run(beforeView) and #shown==5)
tool="loupe"
print("Radial menu workspace checks passed")
local rating=Json.encode({op="panelAction",workspace="Library",command="rating",argument="4"})
assert(not Studio.run(rating) and stars==0)
module="library"
assert(not Studio.run(Json.encode({op="panelAction",workspace="Library",command="resetAll"})))
assert(not Studio.run(Json.encode({op="panelAction",workspace="Library",command="rating",argument="12"})))
assert(Studio.run(rating) and stars==4)
module="develop"
print("Workspace, custom layout and selected-mask guards passed.")
print("Basic panel snapshots, edits, stale sequences, ranges and selection guards passed.")
