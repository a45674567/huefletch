local App = import "LrApplication"
local Filters = {}
local flags={Picked="flagged",Rejected="rejected",Unflagged="unflagged"}
local labels={Red=1,Yellow=2,Green=3,Blue=4,Purple=5}
function Filters.source(c)
    local sources={}
    for _,source in ipairs(c:getActiveSources()) do sources[#sources+1]=tostring(source) end
    table.sort(sources)
    return table.concat(sources,"|")
end
local last
-- The SDK can return nested, untagged arrays in columnBrowserDesc.
local function clone(v,depth)
    if type(v)~="table" then return v end
    assert(depth<10,"Unexpected metadata filter")
    local out={}
    for k,x in pairs(v) do out[k]=clone(x,depth+1) end
    return out
end
local function same(a,b)
    if type(a)~="table" or type(b)~="table" then return a==b end
    for k,v in pairs(a) do if not same(v,b[k]) then return false end end
    for k in pairs(b) do if a[k]==nil then return false end end
    return true
end
function Filters.apply(c,key,filterName)
    assert(c.getCurrentViewFilter and c.setViewFilter,"Filters unavailable")
    local original=clone(c:getCurrentViewFilter(),0)
    local source=Filters.source(c)
    if key=="Restore" then
        assert(last and last.catalog==c and last.source==source and same(original,last.expected),
            "No unchanged filter to restore")
        assert(c:setViewFilter(last.before)~=nil,"Cannot restore filter")
        assert(same(c:getCurrentViewFilter(),last.before),"Filter restore not confirmed")
        last=nil
        return "Previous filter restored"
    end
    local nextFilter={}
    for k,v in pairs(original) do nextFilter[k]=v end
    nextFilter.filtersActive=true
    local preset
    if key=="Named preset" then
        assert(type(filterName)=="string" and #filterName<=256 and App.viewFilterPresets,"Enter a filter preset name")
        local choices=App.viewFilterPresets()
        preset=assert(choices[filterName],"Filter preset not found")
        assert(type(preset)=="string" and #preset>0,"Unsupported filter preset")
    elseif key=="Masters" or key=="Virtual copies" or key=="Videos" then
        nextFilter.whichCopies=({Masters="masterImages",["Virtual copies"]="virtualCopies",Videos="videos"})[key]
    elseif key=="Clear attributes" then nextFilter.filtersActive=false
    elseif flags[key] then nextFilter.pick=flags[key]
    elseif key=="Edited" or key=="Unedited" then nextFilter.edit=key:lower()
    elseif labels[key] then
        for i=1,5 do nextFilter["label"..i]=labels[key]==i end
        nextFilter.customLabel=false
        nextFilter.nolabel=false
    elseif type(key)=="string" and key:match("^[1-5] stars$") then
        nextFilter.minRating=tonumber(key:sub(1,1))
        nextFilter.ratingOp=">="
    else error("Unknown filter") end
    local changed=c:setViewFilter(preset or clone(nextFilter,0))
    assert(changed~=nil,"Filter unavailable")
    local actual,activeName=c:getCurrentViewFilter()
    if changed then
        last={catalog=c,source=source,before=original,expected=clone(actual,0)}

    end
    if preset then
        assert(activeName==filterName,"Check the active Library filter")
        return "Filter preset applied"
    end
    for k,v in pairs(nextFilter) do
        assert(same(actual[k],v),"Filter changed unexpectedly. Check Library.")
    end
    return "Filter · "..key
end
return Filters
