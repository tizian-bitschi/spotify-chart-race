// Daily cumulative history. A series contains only the dates on which listening occurred.
function artistChart(canvas,data){
  const c=canvas.getContext('2d'), {days,names,series,step,cues}=data;
  const portrait=leaderPortrait(c,data.portraits);
  const ink='#121125',base='#1E1C35',paper='#FFF9EA',light='#C3BFD8',lilac='#B4A3FF',lime='#DEFF60';
  const colors=[lime,'#FF866D','#6CE9FF','#FFB9EB','#FFCA56','#C5A6FF','#74E899','#F89C47','#85B0FF','#FD789B','#70DED2','#FFA88E','#D6CE76','#AFEEA6','#E193FF','#F9DBB2','#A5CEFF','#FD92CC','#9B94F8','#FFAA68','#D4F4FA','#FF706B','#8BDEBD','#FFF199','#BBA6FF','#F3B1A2','#8CCBFF','#C6F199','#FE90A6','#86FFFF'];
  const color=id=>colors[id%colors.length];
  const zero=Date.parse(data.date+'T00:00:00Z'),unit=86400000;
  const months=['JAN','FEB','MAR','APR','MAY','JUN','JUL','AUG','SEP','OCT','NOV','DEC'];
  const fmt=new Intl.NumberFormat('en-US',{maximumFractionDigits:0});
  const X=112,R=710,T=288,B=960,H=B-T,W=R-X;
  function box(x,y,w,h,fill){c.fillStyle=fill;c.fillRect(x,y,w,h)}
  function dot(x,y,r,fill){c.fillStyle=fill;c.beginPath();c.arc(x,y,r,0,Math.PI*2);c.fill()}
  function stroke(x1,y1,x2,y2,f,width=1){c.beginPath();c.moveTo(x1,y1);c.lineTo(x2,y2);c.lineWidth=width;c.strokeStyle=f;c.stroke()}
  function label(msg,x,y,size,fill,width,align='left',heavy=false){
    c.fillStyle=fill;c.textAlign=align;c.textBaseline='middle';
    c.font=heavy?'900 '+size+'px "Arial Black",Arial,sans-serif':'bold '+size+'px Arial,sans-serif';
    msg=String(msg);
    if(c.measureText(msg).width>width*1.32){
      while(msg.length>1&&c.measureText(msg+'…').width>width*1.28)msg=msg.slice(0,-1);
      msg=msg.trimEnd()+'…';
    }
    c.fillText(msg,x,y,width);
  }
  function countAt(id,i){
    const events=series[id];let a=0,b=events.length;
    while(a<b){const m=(a+b)>>1;if(events[m][0]<=i)a=m+1;else b=m}
    return a?events[a-1][1]:0;
  }
  function path(id,day,x,y,amount,weight,opacity){
    const events=series[id];
    c.save();c.globalAlpha=opacity;c.strokeStyle=color(id);c.lineWidth=weight;
    c.beginPath();let last=0;
    c.moveTo(x(events[0][0]),y(0));
    for(const [d,n] of events){
      if(d>day)break;
      if(last>0)c.lineTo(x(d-1),y(last));
      c.lineTo(x(d),y(n));last=n;
    }
    c.lineTo(x(day),y(amount));c.stroke();
    dot(x(day),y(amount),weight*.95,color(id));c.restore();
  }
  const first=new Date(zero);
  function axes(day,x,y,max){
    const approx=max/60000/5;
    const power=10**Math.floor(Math.log10(approx));
    const scale=power*[1,1.5,2,2.5,4,5,7.5,10].find(v=>v*power>=approx);
    for(let n=0;n*scale<=max/60000;n++){
      const minutes=n*scale, yy=y(minutes*60000);
      stroke(X,yy,R,yy,'#3D3955',2);
      label(minutes>=1000?Number((minutes/1000).toFixed(2))+'k':Number(minutes.toFixed(2)),X-15,yy,25,light,79,'right');
    }
    const length=Math.max(1,day);
    if(length<60){
      const inc=length<9?2:length<24?5:10;
      for(let d=0;d<=day;d+=inc){
        const dt=new Date(zero+unit*d),xx=x(d);
        stroke(xx,T,xx,B,'#302D48',1.5);
        label(dt.getUTCDate()+' '+months[dt.getUTCMonth()],xx,B+35,23,light,81,'center');
      }
    }else{
      const inc=day<185?1:day<365?2:day<730?4:day<1100?6:day<2620?12:day<4090?24:36;
      const start=first.getUTCFullYear()*12+first.getUTCMonth();
      const last=new Date(zero+unit*day);
      const maximum=last.getUTCFullYear()*12+last.getUTCMonth();
      let previous=X;
      label(day<1100?months[first.getUTCMonth()]+' '+String(first.getUTCFullYear()).slice(-2):first.getUTCFullYear(),X,B+35,25,light,92,'center');
      for(let m=start+1;m<=maximum;m++){
        if(m%inc)continue;
        const yr=Math.floor(m/12),mo=m%12,xx=x((Date.UTC(yr,mo,1)-zero)/unit);
        if(xx-previous<88)continue;
        stroke(xx,T,xx,B,'#302D48',1.5);
        label(inc<12?months[mo]+' '+String(yr).slice(-2):yr,xx,B+35,25,light,86,'center');
        previous=xx
      }
    }
    stroke(X,T,X,B,'#716E8B',2);stroke(X,B,R,B,'#716E8B',2);
    stroke(R,T,R,B,'#706B8E',2);
  }
  const draw=seconds=>{
    const day=artistDay(seconds,step,days.length);
    const i=Math.floor(day), f=day-i;
    const order=days[i].map(([id])=>id);
    const leader=order[0],pinned=data.focus??null;
    const dt=new Date(zero+i*unit);
    const plotted=new Set(order);
    if(pinned!==null && series[pinned][0][0]<=i)plotted.add(pinned);
    const values=new Map();
    for(const id of plotted){
      values.set(id,countAt(id,i)*(1-f)+countAt(id,i+1)*f);
    }
    const value=id=>values.get(id)??0;
    const max=Math.max(60000,Math.max(...values.values())*1.07);
    const x=d=>X+d/Math.max(1,day)*W,y=n=>B-n/max*H;
    c.lineJoin='round';c.lineCap='round';c.globalAlpha=1;
    box(0,0,1080,1920,ink);box(0,0,1080,180,lilac);
    for(let i=0;i<8;i++)dot(1072,-40,215-i*24,i%2?lilac:ink);
    label('ALL-TIME',72,49,35,ink,370,'left',true);
    label('ARTISTS',68,118,92,ink,478,'left',true);
    box(597,41,300,98,ink);
    label(months[dt.getUTCMonth()]+' '+dt.getUTCFullYear(),747,92,45,lime,270,'center',true);
    label('LISTENING MINUTES',X,229,28,light,399,'left',true);
    label('SINCE '+months[first.getUTCMonth()]+' '+first.getUTCFullYear(),1004,229,26,lilac,335,'right');
    axes(day,x,y,max);
    const labels=pinned===null?order.slice(0,5):[pinned,...order.filter(id=>id!==pinned).slice(0,3)];
    const featured=labels.filter(id=>value(id)>0).sort((a,b)=>value(b)-value(a));
    for(const id of [...plotted].reverse()){
      if(featured.includes(id))continue;
      path(id,day,x,y,value(id),2.6,pinned===null?.38:.12);
    }
    for(const id of [...featured].reverse()){
      if(pinned!==null&&pinned===id)continue;
      path(id,day,x,y,value(id),id===leader?7:4.7,pinned===null?1:.48);
    }
    if(pinned!==null&&value(pinned)>0)path(pinned,day,x,y,value(pinned),7,1);
    // Stagger endpoints without moving the data points.
    const spacing=86;
    const ends=featured.map(id=>y(value(id)));
    for(let n=1;n<ends.length;n++)ends[n]=Math.max(ends[n],ends[n-1]+spacing);
    if(ends.length)ends[ends.length-1]=Math.min(ends[ends.length-1],B-18);
    for(let n=ends.length-2;n>=0;n--)ends[n]=Math.min(ends[n],ends[n+1]-spacing);
    for(let n=0;n<featured.length;n++){
      const id=featured[n],v=value(id),yy=ends[n];
      c.beginPath();c.moveTo(R+5,y(v));c.bezierCurveTo(R+29,y(v),R+27,yy,R+56,yy);
      c.strokeStyle=color(id);c.lineWidth=2.4;c.stroke();
      label(names[id],R+66,yy-14,28,color(id),262);
      label(fmt.format(v/60000),R+66,yy+22,34,paper,240,'left',true);
    }
    box(0,1032,1080,706,base);
    label('TOP 30',69,1072,32,lime,217,'left',true);
    label('MINUTES',1000,1073,25,light,275,'right');
    stroke(540,1120,540,1701,'#49455F',2);
    for(let rank=0;rank<30;rank++){
      const id=order[rank],left=rank>=15?569:68,yy=1127+(rank%15)*40.6;
      label(String(rank+1).padStart(2,'0'),left,yy,25,light,39);
      if(id===undefined)continue;
      const emph=featured.includes(id);
      dot(left+55,yy,7,color(id));
      label(names[id],left+74,yy,28,emph?color(id):paper,246);
      label(fmt.format(value(id)/60000),left+438,yy,28,paper,107,'right');
    }
    const cue=cues.filter(([n])=>n<=i).at(-1);
    for(let k=0;k<4;k++)dot(127,1826,63-k*12,k%2?ink:'#38314E');
    dot(127,1826,23,color(leader));dot(127,1826,6,ink);
    dot(127+15*Math.cos(seconds*2),1826+15*Math.sin(seconds*2),3,ink);
    portrait(leader,127,1826,63);
    label(names[leader],222,1807,40,color(leader),756,'left',true);
    label(cue?.[1]||'All-time leader',222,1854,32,paper,755);
    return i;
  };
  return draw;
}
