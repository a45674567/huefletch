-- Normalized rectangle geometry in the unrotated image plane.
local Crop = {}
local Tasks = import 'LrTasks'
local D = import "LrDevelopController"
local Json = require "Json"
local ids = {"CropLeft", "CropTop", "CropRight", "CropBottom"}
local function clamp(x,a,b) return math.min(math.max(x,a),b) end
local function valid(r)
    for i=1,4 do
        if not Json.isFinite(r[i]) or r[i]<0 or r[i]>1 then return false end
    end
    return r[3]-r[1]>=0.05-1e-9 and r[4]-r[2]>=0.05-1e-9
end
local handles={NW=true,N=true,NE=true,W=true,E=true,SW=true,S=true,SE=true,Pan=true,Zoom=true}
function Crop.move(r,handle,x,y,ratio)
    assert(valid(r) and handles[handle],"Unsupported crop or handle")
    local l,t,bottomRight,b=r[1],r[2],r[3],r[4]
    local w,h=bottomRight-l,b-t
    if handle=="Pan" then
        x,y=clamp(x,-l,1-bottomRight),clamp(y,-t,1-b)
        return {l+x,t+y,bottomRight+x,b+y}
    end
    local sx=handle:find("W") and -1 or handle:find("E") and 1 or 0
    local sy=handle:find("N") and -1 or handle:find("S") and 1 or 0
    local ax,ay=l+(1-sx)*w/2,t+(1-sy)*h/2
    local fx,fy=sx*x/w,sy*y/h
    local scale=1+(math.abs(fx)>math.abs(fy) and fx or fy)
    if handle=="Zoom" then scale=1-y end
    if ratio then
        assert(Json.isFinite(ratio) and ratio>0,"Invalid ratio")
        w,h=math.min(w,h*ratio),math.min(h,w/ratio)
        scale=1
    end
    local function room(a,s)
        if s<0 then return a elseif s>0 then return 1-a end
        return 2*math.min(a,1-a)
    end
    local low,high=math.max(.05/w,.05/h),math.min(room(ax,sx)/w,room(ay,sy)/h)
    assert(low<=high+1e-8,"Ratio does not fit this crop")
    scale=clamp(scale,low,high)
    local result={ax-(1-sx)*w*scale/2,ay-(1-sy)*h*scale/2,ax+(1+sx)*w*scale/2,ay+(1+sy)*h*scale/2}
    for i=1,4 do result[i]=clamp(result[i],0,1) end
    assert(valid(result),"Invalid crop")
    return result
end
local function read()
    local r={}
    for i,id in ipairs(ids) do r[i]=D.getValue(id) end
    assert(valid(r),"Crop edges unavailable or too small")
    return r
end
local ratios={["1:1"]=1,["4:5"]=4/5,["4:3"]=4/3,["5:7"]=5/7,["2:3"]=2/3,["16:9"]=16/9,Original=1}
function Crop.apply(session,req,guard)
    local h=req.handle
    if h=="Reset" then
        assert(D.resetCrop,"Reset unavailable")
        guard()
        D.resetCrop()
        session.frame=nil
        return "Crop reset"
    end
    assert(D.getValue("straightenAngle")==0,"Use Lightroom for rotated crops")
    local r=read()
    if session.frame then
        for i=1,4 do
            assert(math.abs(session.frame[i]-r[i])<0.0002,"Crop changed or still rendering. Reconnect Studio.")
        end
    end
    if h=="Center" then
        req={x=(1-r[1]-r[3])*50,y=(1-r[2]-r[4])*50}
        h="Pan"
    end
    local ratio
    if ratios[h] then
        local dims=session.photo:getRawMetadata("dimensions")
        assert(dims and dims.width and dims.height,"Image dimensions unavailable")
        local orientation=session.photo:getRawMetadata("orientation")
        assert(orientation=="AB" or orientation=="BA","Use Lightroom ratios for rotated images")
        ratio=h=="Original" and 1 or ratios[h]*dims.height/dims.width
        h="Zoom"
    end
    local target=Crop.move(r,h,req.x/100,req.y/100,ratio)
    for pass=1,2 do
        for i,id in ipairs(ids) do
            local outward=(target[i]-r[i])*(i<=2 and -1 or 1)>0
            if (pass==1)==outward and math.abs(target[i]-r[i])>1e-8 then
                guard()
                D.setValue(id,target[i])
                session.written[#session.written+1]=id
            end
        end
    end
    -- Setters are asynchronous. Never acknowledge an unverified frame.
    for attempt=1,13 do
        guard()
        local actual=read()
        local matched=true
        for i=1,4 do
            if math.abs(target[i]-actual[i])>=0.0002 then matched=false end
        end
        if matched then session.frame=actual break end
        assert(attempt<13,"Crop readback differs. Inspect Lightroom and relink.")
        Tasks.sleep(.025)
    end
    return string.format("Crop %.1f%% × %.1f%%",100*(target[3]-target[1]),100*(target[4]-target[2]))
end
return Crop
