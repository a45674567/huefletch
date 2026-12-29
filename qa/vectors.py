import csv
import sys
import pathlib

from lupa.lua51 import LuaRuntime

assert __debug__

path = pathlib.Path(sys.argv[1]).resolve()
source = (
    (pathlib.Path(sys.argv[2]) / "BasicPanel.lua")
    .read_text()
    .replace("Lightroom/Huefletch.lrplugin", str(path))
)
lua = LuaRuntime()
lua.execute(
    "print=function() end\n"
    + source
    + """
sdk.LrDevelopController.getRange=function(id)
 if id:find('Hue') then return 0,360 end
 if id:find('Sat') then return 0,100 end
 return -100,100
end
module='develop';tool='loupe';selected=1
function run_case(n,group,h,s,l,x,y,z)
 local ch=grades[n]
 values[ch[1]]=h;values[ch[2]]=s;values[ch[3]]=l
 local ok,t=Studio.run(Json.encode({op="arm",group=group}))
 assert(ok and t:sub(1,4)=="HF5/",t)
 local result,msg=Studio.run(Json.encode({op="edit",ticket=t:sub(5),seq=1,x=x,y=y,z=z,reset=false}))
 assert(result,msg)
 return values[ch[1]],values[ch[2]],values[ch[3]]
end
"""
)
count = 0
for row in csv.reader(open(pathlib.Path(__file__).with_name("grade-vectors.csv"))):
    data = list(map(int, row))
    for i, group in enumerate(["Shadows", "Midtones", "Highlights", "Global"], 1):
        actual = lua.globals().run_case(i, group, *data[:6])
        assert list(actual) == data[6:], (group, data, actual)
        count += 1
print(count, "grading checks passed with the downloaded adapter")

assert count == 576
