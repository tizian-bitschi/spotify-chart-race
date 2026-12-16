import {readFileSync} from "node:fs";
import {execFileSync} from "node:child_process";
if (process.argv[2] === "render") {
 const seconds = Number(readFileSync("index.html","utf8").match(/data-duration="([^"]+)"/)[1]);
 execFileSync("ffmpeg",["-v","error","-f","lavfi","-i","color=s=1080x1920:r=30","-frames:v",String(Math.round(seconds*30)),"-preset","ultrafast",process.argv[process.argv.indexOf("--output")+1]]);
}
