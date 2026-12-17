// Deterministic canvas shared by the standalone viewer and the video.
function artistChart(canvas,data){
  const c=canvas.getContext('2d'), {days,names,date,step,cues}=data;
  const portrait=leaderPortrait(c,data.portraits);
  const ink='#141226',paper='#FFF9E8',lime='#DBFF61',muted='#B9B5D2',violet='#B3A4FF';
  const accents=['#87D9FF','#FF91BB','#FFBA75','#70E5B9','#B9AEFF','#FF947C','#E7A8FF'];
  const origin=Date.parse(date+'T00:00:00Z'), ms=86400000;
  const en=new Intl.NumberFormat('en-US',{maximumFractionDigits:0});
  const months=['JAN','FEB','MAR','APR','MAY','JUN','JUL','AUG','SEP','OCT','NOV','DEC'];
  const clamp=x=>Math.min(1,Math.max(0,x));
  const ease=x=>{x=clamp(x);return x*x*(3-2*x)};
  function rect(x,y,w,h,color){c.fillStyle=color;c.fillRect(x,y,w,h)}
  function circle(x,y,r,color){c.fillStyle=color;c.beginPath();c.arc(x,y,r,0,Math.PI*2);c.fill()}
  function label(msg,x,y,size,color,width,bold=true,align='left'){
    c.fillStyle=color;c.textAlign=align;c.textBaseline='middle';
    c.font=bold?'900 '+size+'px "Arial Black", Arial, sans-serif':'bold '+size+'px Arial, sans-serif';
    msg=String(msg);
    if(c.measureText(msg).width>width*1.48){
      while(msg.length>1&&c.measureText(msg+'…').width>width*1.39)msg=msg.slice(0,-1);
      msg=msg.trimEnd()+'…';
    }
    c.fillText(msg,x,y,width);
  }
  function ruler(day){
    const t=origin+day*ms,dt=new Date(t),yr=dt.getUTCFullYear(),m=dt.getUTCMonth();
    rect(0,227,1080,99,'#292442');
    for(let i=-6;i<=6;i++){
      const d=new Date(Date.UTC(yr,m+i,1)), x=540+(d.getTime()-t)/ms*4.5;
      if(x<0||x>1080)continue;
      rect(x,233,3,14,muted);
      const alpha=clamp((Math.abs(x-540)-161)/45);
      c.globalAlpha=alpha;
      label(months[d.getUTCMonth()],x,283,30,muted,115,false,'center');
      c.globalAlpha=1;
    }
    rect(387,227,306,99,lime);
    label(months[m]+' '+yr,540,278,45,ink,274,true,'center');
    c.beginPath();c.moveTo(525,326);c.lineTo(555,326);c.lineTo(540,340);c.fillStyle=lime;c.fill();
  }
  // Sample nearby rank positions to give even a one-day overtake a short visible path.
  const positions=days.map(day=>new Map(day.map(([id,n],i)=>[id,[i,n]])));
  return function draw(seconds){
    const t=Math.max(0,Math.min(seconds,data.duration));
    const day=artistDay(t,step,days.length);
    const i=Math.floor(day),j=Math.min(days.length-1,i+1),f=day-i;
    const winner=days[i][0][0],peak=days[i][0][1]*(1-f)+days[j][0][1]*f;
    rect(0,0,1080,1920,ink);
    rect(0,0,1080,227,violet);
    for(let k=0;k<8;k++)circle(1030,16,243-k*27,k%2?violet:ink);
    label('ALL-TIME',98,69,47,ink,440);
    label('ARTISTS',91,156,113,ink,612);
    c.save();c.translate(787,119);c.rotate(-.13+.045*Math.sin(t*1.2));
    c.beginPath();
    for(let n=0;n<40;n++){const a=n*Math.PI/20,r=n%2?95:115;c.lineTo(r*Math.cos(a),r*Math.sin(a))}
    c.closePath();c.fillStyle=lime;c.fill();
    label('TOP',0,-32,33,ink,105,true,'center');label('30',0,25,81,ink,130,true,'center');c.restore();
    ruler(day);
    label('#',89,369,27,muted,36);
    label('ARTIST',148,369,27,muted,320);
    label('MINUTES',955,369,27,muted,218,true,'right');
    const y0=419,dy=43;
    const movers=[];
    const radius=Math.min(3,Math.max(1,.17/step));
    const a=Math.max(0,Math.floor(day-radius)),b=Math.min(days.length-1,Math.ceil(day+radius));
    const ids=new Set();
    // Future ranks guide motion only once an artist has appeared.
    for(let n=a;n<=i;n++)for(const [id] of days[n])ids.add(id);
    for(const id of ids){
      let rank=0,weight=0,visible=0,nearest=0,best=Infinity;
      for(let n=a;n<=b;n++){
        const w=ease(1-Math.abs(day-n)/(radius+.25)),pos=positions[n].get(id);
        if(!w)continue;
        weight+=w;
        rank+=w*(pos?pos[0]:30);
        if(pos){visible+=w;if(Math.abs(day-n)<best){best=Math.abs(day-n);nearest=pos[1]}}
      }
      const here=positions[i].get(id),next=positions[j].get(id);
      const val=(here?.[1]??nearest)*(1-f)+(next?.[1]??nearest)*f;
      if(!weight||!visible)continue;
      const settled=clamp((t-(days.length-1)*step)/.25);
      const loc=rank/weight*(1-settled)+(here?.[0]??30)*settled;
      const opacity=visible/weight*(1-settled)+(here?1:0)*settled;
      movers.push({id,loc,opacity,val});
    }
    for(let r=0;r<30;r++){
      const y=y0+r*dy;
      if(r%5===4)rect(80,y+21,884,1,'#38334d');
      label(String(r+1).padStart(2,'0'),86,y,28,r===0?lime:muted,46,false,'left');
    }
    c.save();c.beginPath();c.rect(137,396,850,dy*30);c.clip();
    for(const {id,loc,val,opacity} of movers.sort((x,y)=>x.val-y.val)){
      if(opacity<.02)continue;
      const y=y0+loc*dy,lead=id===winner;
      c.globalAlpha=opacity;
      const color=lead?lime:accents[id%accents.length];
      rect(142,y-19,826,38,ink);
      label(names[id],149,y,32,lead?lime:paper,338,lead);
      const w=Math.min(312,312*val/peak);
      rect(505,y-9,312,18,'#2E2945');rect(505,y-9,w,18,color);
      label(en.format(val/60000),956,y,31,lead?lime:paper,123,true,'right');
    }
    c.restore();c.globalAlpha=1;
    rect(0,1722,1080,198,'#242039');
    circle(154,1813,67,ink);
    for(let r=32;r<66;r+=10){c.beginPath();c.arc(154,1813,r,0,Math.PI*2);c.strokeStyle='#4D466B';c.lineWidth=2;c.stroke()}
    circle(154,1813,24,lime);circle(154,1813,6,ink);
    circle(154+16*Math.cos(t*2),1813+16*Math.sin(t*2),3,ink);
    portrait(winner,154,1813,67);
    const active=cues.filter(([n])=>n<=i).at(-1);
    label(names[winner],251,1788,40,lime,675);
    label(active?.[1]||'All-time leader',251,1840,32,paper,707,false);
    rect(0,1908,1080*clamp(day/Math.max(1,days.length-1)),12,lime);
    return i;
  }
}
