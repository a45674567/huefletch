-- Run from the repository root with Lua 5.1 or later. No Adobe installation required.
package.path="Lightroom/Huefletch.lrplugin/?.lua;"..package.path
local time,tool,selected,writes=1,"loupe",1,0
local photo={localIdentifier=1}
local catalog={getTargetPhoto=function() return photo end,getTargetPhotos=function()
    return selected==1 and {photo} or {photo,photo}
end}
local values={Exposure=0.1,Contrast=10,Highlights=-50,Shadows=20}
local changeDuringRead=false
local sdk={
    LrApplication={activeCatalog=function() return catalog end},
    LrApplicationView={getCurrentModuleName=function() return "develop" end},
    LrDate={currentTime=function() return time end},LrTasks={pcall=pcall},
    LrDevelopController={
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
print("Basic panel snapshots, edits, stale sequences, ranges and selection guards passed.")
