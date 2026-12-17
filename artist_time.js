function artistDay(seconds,step,dayCount){
  const position=Math.max(0,seconds/step);
  // Snap division errors such as 0.3 / 0.1 to the intended day boundary.
  return Math.min(dayCount-1,Math.max(position,Math.floor(position+1e-8)));
}

function leaderPortrait(c, portraits) {
  const images = new Map();
  for (const [id, src] of Object.entries(portraits || {})) {
    const image = new Image();
    image.src = src;
    images.set(Number(id), image);
  }
  return (id, x, y, radius) => {
    const image = images.get(id);
    if (!image?.naturalWidth) return;
    const size = Math.min(image.naturalWidth, image.naturalHeight);
    c.save();
    c.beginPath();
    c.arc(x, y, radius, 0, Math.PI * 2);
    c.clip();
    c.drawImage(image, (image.naturalWidth-size)/2, (image.naturalHeight-size)/2, size, size,
                x-radius, y-radius, radius*2, radius*2);
    c.restore();
  };
}
