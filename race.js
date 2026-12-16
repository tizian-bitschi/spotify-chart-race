function raceChart(canvas, {weeks, tracks, step, window_days, ranking, artist_mode: artistMode, offset_seconds = 0}, photos){
const byTime=artistMode||ranking==='minutes';
const value=row=>byTime?row.ms:row.n;
const display=v=>byTime?(v/60000).toFixed(v<6000000?1:0):String(Math.max(1,Math.round(v)));
const c=canvas.getContext('2d'), ink='#151224', paper='#FFF9E9', tau=Math.PI*2;
const palette=[['#ff8065','#ffe35c'],['#bcb0ff','#edff65'],['#64eac7','#ff94d1'],['#ff9bda','#ffec61'],['#ffce57','#98adff'],['#9dea68','#ffabde']];
const pics={}, colors={};
let currentSeconds=0;
const seed=k=>parseInt(k.slice(0,7),16);
function col(k){return colors[k]||palette[seed(k)%palette.length]}
function rect(x,y,w,h,f){c.fillStyle=f;c.fillRect(x,y,w,h)}
function disc(x,y,r,f){c.fillStyle=f;c.beginPath();c.arc(x,y,r,0,tau);c.fill()}
function label(s,x,y,size,f,max=980,weight=900,align='left'){
 c.font=weight+' '+size+'px '+(weight===900?'"Arial Black", Arial':'Arial')+',sans-serif';c.fillStyle=f;c.textAlign=align;c.textBaseline='middle';
 s=String(s);if(c.measureText(s).width>max*1.25){while(s.length>1&&c.measureText(s+'…').width>max*1.24)s=s.slice(0,-1);s+='…'}
 c.fillText(s,x,y,max)
}
function burst(x,y,r,f,angle,n=14){
 c.beginPath();for(let j=0;j<2*n;j++){let a=angle+j*Math.PI/n,b=r*(j%2?.71:1);c.lineTo(x+b*Math.cos(a),y+b*Math.sin(a))}c.closePath();c.fillStyle=f;c.fill()
}
function sleeve(k,x,y,d){
 const t=tracks[k],im=pics[k];
 if(artistMode){
   c.save();c.beginPath();c.arc(x+d/2,y+d/2,d/2,0,tau);c.clip();
   if(im?.naturalWidth){
     const side=Math.min(im.naturalWidth,im.naturalHeight);
     c.drawImage(im,(im.naturalWidth-side)/2,(im.naturalHeight-side)/2,side,side,x,y,d,d);
   }else{
     rect(x,y,d,d,ink);label(t.title.split(' ').map(w=>w[0]).slice(0,2).join('').toUpperCase(),x+d/2,y+d/2,d*.4,paper,d*.78,900,'center');
   }
   c.restore();return;
 }
 if(im&&im.naturalWidth){c.drawImage(im,x,y,d,d);return}
 const [a,b]=col(k),h=seed(k);c.save();c.translate(x,y);c.scale(d/300,d/300);c.beginPath();c.rect(0,0,300,300);c.clip();
 rect(0,0,300,300,b);c.save();c.translate(150,160);c.rotate(h%8*.4);
 for(let i=0;i<8;i++){c.rotate(tau/8);c.fillStyle=i%2?ink:a;c.beginPath();c.ellipse(82,0,85,33,0,0,tau);c.fill()}
 c.restore();disc(150,160,63,ink);disc(150,160,48,b);label(t.artist[0].toUpperCase(),150,160,66,ink,80,900,'center');
 if(d>100){rect(0,0,300,45,ink);label(t.artist.toUpperCase(),12,22,25,paper,274);rect(0,262,300,38,ink);label(t.album||t.title,12,281,21,paper,274,700)}
 c.restore()
}
const smooth=x=>{x=Math.max(0,Math.min(1,x));return x*x*(3-2*x)};
const month=['JAN','FEB','MAR','APR','MAY','JUN','JUL','AUG','SEP','OCT','NOV','DEC'];

function hero(k,top,b,time,sub){
 const track=tracks[k];
 c.save();c.translate(265,523+5*Math.sin(time*1.7));c.rotate(-.07+.028*Math.sin(time*2.1));
 disc(78,2,145,ink);
 for(let j=0;j<9;j++){c.beginPath();c.arc(78,2,68+j*8,0,tau);c.strokeStyle='#464152';c.lineWidth=2;c.stroke()}
 disc(78,2,57,b);disc(78+41*Math.cos(time*3),2+41*Math.sin(time*3),7,ink);disc(78,2,9,ink);
 if(artistMode){disc(0,0,156,ink);disc(0,0,153,paper)}else rect(-142,-137,300,300,ink);sleeve(k,-150,-150,300);c.restore();
 label('#1',507,411,61,ink,130);label(display(top)+(byTime?' MIN':top===1?' PLAY':' PLAYS'),657,413,31,ink,205,700);
 let title=track.title.replace(/\s*\((?:feat\.|long edit)[^)]*\)$/i,""),words=title.split(' '),split=0;
 if(title.length>11&&words.length>1){
 for(let j=1;j<words.length;j++){let len=words.slice(0,j).join(' ').length;if(!split||Math.abs(title.length/2-len)<Math.abs(title.length/2-split))split=len}}
 let lines=split?[title.slice(0,split),title.slice(split+1)]:[title];
 lines.forEach((v,j)=>label(v,505,lines.length===1?528:496+j*63,Math.min(lines.length===1?70:58,Math.max(31,Math.floor(625/v.length))),ink,373));
 label(sub||track.artist,509,635,artistMode?32:40,ink,367,700);

}
// UTC calendar arithmetic keeps every day equally wide across DST.
const origin=Date.parse(weeks[0].date+'T00:00:00Z'), dayMs=86400000;
const calendar=Array.from({length:weeks.length+100},(_,idx)=>{
 const d=new Date(origin+(idx-50)*dayMs);
 return {day:d.getUTCDate(),m:d.getUTCMonth(),y:d.getUTCFullYear()};
});
function mast(time,w,i,a,b){
 rect(0,0,1080,702,a);
 for(let n=0;n<6;n++){c.lineWidth=13;c.strokeStyle=ink;c.beginPath();c.arc(-111,-32,65+n*30,0,tau);c.stroke()}
 burst(1024,23,218,b,time*.16,17);burst(1024,23,132,ink,-time*.1,17);
 label('TOP 10',120,96,98,ink,387);
 label('LAST '+window_days+' DAYS',810,101,39,ink,287,900,'right');
}
function calendarBand(t,current){
 const wide=window_days===30,point=wide?720:540, pitch=wide?20:62;
 const accent='#E1FF65', x=j=>point+(j-t)*pitch;
 c.save();c.beginPath();c.rect(0,164,1080,186);c.clip();
 rect(0,164,1080,186,ink);
 const segments=new Map();
 for(let j=current-40;j<=current+20;j++){
    const d=calendar[j+50],start=j+1-d.day;
    if(!segments.has(start))segments.set(start,d);
 }
 for(const [start,d] of segments){
   const count=new Date(Date.UTC(d.y,d.m+1,0)).getUTCDate();
   const left=x(start),right=x(start+count);
   const cx=Math.max(left+149,Math.min(wide?540:point,right-149));
   rect(left,164,right-left,69,d.m%2?'#38314F':'#2B2542');
   label(month[d.m]+' '+d.y,cx,198,41,paper,264,900,'center');
   if(left>=0&&left<=1080)rect(left-2,164,4,144,d.m===0?accent:'#8b82a5');
 }
 // The highlighted band represents the rolling window.
 rect(point-pitch*(window_days-.5),234,pitch*window_days,74,'rgba(225,255,101,.09)');
 rect(point-pitch*(window_days-.5),308,pitch*window_days,5,accent);
 for(let j=current-40;j<=current+20;j++){
   const d=calendar[j+50],cx=x(j+.5);
   const near=1-smooth(Math.abs(cx-point)/(pitch*1.02));
   const active=j===current;
   rect(x(j)-1,234,2,12,'#8e849f');
   if(wide){
      const major=(d.day%5===0);
      if(major&&Math.abs(cx-point)>67){
         label(String(d.day).padStart(2,'0'),cx,275,32,cx<point?paper:'#afaac1',54,900,'center');
      }
      continue;
   }
   label(String(d.day).padStart(2,'0'),cx,275,32+9*near,active?accent:cx<point?paper:'#afaac1',54,900,'center');
 }
 if(wide){
   disc(point,270,36,accent);
   label(String(calendar[current+50].day).padStart(2,'0'),point,271,37,ink,56,900,'center');
 }
 c.fillStyle=accent;c.beginPath();c.moveTo(point,298);c.lineTo(point-17,326);c.lineTo(point+17,326);c.closePath();c.fill();
 rect(point-4,324,8,26,accent);
 c.restore();
}
function grid(b){
 rect(0,704,1080,7,b);
 label('RANK',119,757,27,b,98,700);label(artistMode?'ARTIST  /  TRACKS':'TRACK  /  ARTIST',270,757,27,b,380,700);label(byTime?'MIN':'PLAYS',778,757,27,b,115,700,'right');
 for(let n=0;n<9;n++){
   const y=831+n*94;
   label(String(n+2).padStart(2,'0'),120,y,33,'#b3aec6',53);
   rect(184,y-34,68,68,'#292539');disc(218,y,19,'#444058');disc(218,y,6,ink);
   label('—',270,y,32,'#675f7d',80);label('—',777,y,32,'#675f7d',80,700,'right');
   rect(270,y+38,507,5,'#302b42')
 }
}
function slot(entry,y,b,max,val){
 const key=entry.k,v=tracks[key];
 rect(177,y-46,626,92,ink);rect(270,y+38,507,7,'#393349');
 rect(270,y+38,507*val/Math.max(1,max),7,seed(key)%2?b:paper);
 sleeve(key,184,y-34,68);
 label(v.title,270,y-16,34,paper,411);label(entry.sub||v.artist,270,y+17,28,'#ccc7db',419,500);
 label(display(val),777,y,37,b,88,900,'right');
}
function draw(seconds){
 currentSeconds=seconds;
 const time=seconds+offset_seconds;
 const i=Math.min(weeks.length-1,Math.floor(time/step+1e-8)),w=weeks[i],s=time-i*step;
 if(photos){
   for(let j=Math.max(0,i-1);j<=Math.min(i+3,weeks.length-1);j++){
     for(const {k} of weeks[j].rows){
       if(!pics[k] && photos[k])loadPictures({[k]:{cover:photos[k]}});
     }
   }
 }
 const rows=w.rows,old=weeks[i-1]?.rows||[],next=weeks[i+1]?.rows||[];
 const before=s<step/2;
 const A=before&&old.length?old:rows;
 let B=!before&&next.length?next:rows;
 let u=before ? .5+s/step:s/step-.5;
 // A new Top 10 artist may have no listening time before this day.
 if(artistMode && A!==B && B.some(row=>!A.some(prev=>prev.k===row.k))){
   if(before)u=2*s/step;
   else B=A;
 }
 const p=smooth(u);
 const out=!rows.length,drop=out&&old.length;
 const fall=drop?Math.min(1,s/Math.min(.62,step)):1;
 const enter=!out&&i&&!old.length?smooth(s/Math.min(step,.42)):1;
 const ka=A[0]?.k,kb=B[0]?.k;
 const weight=smooth((u-.16)/.68);
 const ca=ka?col(ka):['#c8c3d6','#a29ab8'],cb=kb?col(kb):ca;
 const a=ca[0],b=weight<.5?ca[1]:cb[1];
 rect(0,0,1080,1920,ink);
 mast(time,w,i,a,ca[1]);
 if(ka!==kb){c.save();c.globalAlpha=weight;mast(time,w,i,cb[0],cb[1]);c.restore()}
 calendarBand(Math.min(time/step,weeks.length-1),i);
 if(out){
    rect(0,350,1080,354,'#c8c3d6');c.save();c.globalAlpha=smooth((fall-.59)/.41);rect(122,381,280,280,'#aba5bd');
    disc(262,521,103,'#8e879e');disc(262,521,35,'#c8c3d6');disc(262,521,8,'#8e879e');
    label('#1   —',478,442,61,ink,360);label('No listening',478,538,48,ink,405);label('activity',478,598,48,ink,405);c.restore();
 }
 grid(b);
 c.save();c.beginPath();c.rect(0,350,1080,354);c.clip();
 if(!out){
   const count=Math.round(value(A[0])*(1-p)+value(B[0])*p);
   function layer(k,alpha,shift){
     if(alpha<=0)return;
     c.save();c.globalAlpha=alpha*enter;c.translate(0,shift+115*(1-enter));hero(k,count,col(k)[1],time,(k===rows[0].k?rows[0]:k===ka?A[0]:B[0]).sub);c.restore();
   }
   if(ka===kb)layer(ka,1,0);
   else{layer(ka,1,-358*weight);layer(kb,1,358*(1-weight))}
 }else if(drop){
    c.globalAlpha=1-smooth(fall/.62);c.translate(0,440*fall*fall);hero(old[0].k,value(old[0]),col(old[0].k)[1],time,old[0].sub);
 }
 c.restore();
 c.save();c.beginPath();c.rect(175,785,724,866);c.clip();
 if(drop){
   for(let j=old.length-1;j>=1;j--){
      const q=Math.max(0,Math.min(1,(fall-.023*(10-j))/.78));
      c.globalAlpha=1-smooth((q-.38)/.62);
      slot(old[j],831+(j-1)*94+880*q*q,col(old[0].k)[1],value(old[0]),value(old[j]))
   }
 }else if(!out){
   const from=A.slice(1),to=B.slice(1);
   const keys=[...new Set([...from,...to].map(r=>r.k))];
   const moves=keys.map(key=>{
      const f=from.findIndex(r=>r.k===key),d=to.findIndex(r=>r.k===key);
      const n0=from[f]?value(from[f]):(key===ka?value(A[0]):0),n1=to[d]?value(to[d]):(key===kb?value(B[0]):0);
      const rising=key===kb&&d<0,leaving=key===ka&&f<0;
      const start=f>=0?f:leaving?-1:d+.95;
      const end=d>=0?d:rising?-1:f+1.4;
      const alpha=f<0?smooth((p-.12)/.75):d<0?1-smooth((p-.12)/.75):1;
      const rank=start+(end-start)*p;
      return {key,sub:(p<.5?from[f]:to[d])?.sub||from[f]?.sub||to[d]?.sub,rank,val:n0+(n1-n0)*p,alpha,order:alpha*10-rank*.1};
   }).sort((x,y)=>x.order-y.order);
   for(const m of moves){
     c.globalAlpha=m.alpha*enter;
     if(c.globalAlpha>.005)slot({k:m.key,sub:m.sub},831+m.rank*94+120*(1-enter),b,value(A[0])*(1-p)+value(B[0])*p,m.val)
   }
 }
 c.restore();c.globalAlpha=1;
 label(artistMode?'SPOTIFY  /  ARTISTS':'Spotify listening history',120,1714,28,paper,427,600);
 for(let j=0;j<20;j++){let h=out?5:12+40*(.5+.5*Math.sin(time*4+j*.83));rect(520+j*13,1715-h/2,8,h,j%2?a:b)}
 c.save();c.translate(0,1877);c.rotate(-.045);
 for(let j=-1;j<18;j++){let x=j*92+(time*52)%92;disc(x,0,80,a);disc(x,0,51,b);disc(x,0,27,ink)}
 c.restore();

 return i;
}
function loadPictures(source=tracks){
for(const [k,v] of Object.entries(source))if(v.cover){
 const im=new Image();pics[k]=im;im.onload=()=>{
 const tmp=document.createElement('canvas').getContext('2d');tmp.drawImage(im,0,0,32,32);
 try{let px=tmp.getImageData(0,0,32,32).data,r=0,g=0,b=0,n=0;
 for(let j=0;j<px.length;j+=4){const w=1+Math.max(px[j],px[j+1],px[j+2])-Math.min(px[j],px[j+1],px[j+2]);r+=px[j]*w;g+=px[j+1]*w;b+=px[j+2]*w;n+=w}
 colors[k]=['rgb('+[r,g,b].map(x=>Math.round(x/n*.54+117)).join(',')+')',palette[seed(k)%palette.length][1]]}catch{}
 draw(currentSeconds)};im.src=v.cover
}
}
if(!photos)loadPictures();
return draw;
}
