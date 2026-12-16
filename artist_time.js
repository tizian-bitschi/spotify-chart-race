function artistDay(seconds,step,dayCount){
  const position=Math.max(0,seconds/step);
  // Snap division errors such as 0.3 / 0.1 to the intended day boundary.
  return Math.min(dayCount-1,Math.max(position,Math.floor(position+1e-8)));
}
