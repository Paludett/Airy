// Holo (componente): partículas num contorno de computador, canvas 2D. Modos: static | loop | scroll.
// scroll: partículas "sujas" saem conforme a página rola e o contador [data-gb] sobe. Pausa fora da tela; reduced-motion = quadro final estático.
(()=>{const red=matchMedia('(prefers-reduced-motion:reduce)').matches,root=document.documentElement;
const fallback=document.currentScript.dataset.modo;
const rect=(P,x0,y0,x1,y1,n)=>{const w=x1-x0,h=y1-y0;for(let i=0;i<n;i++){const p=(w+h)*2*i/n;let X,Y;
 if(p<w){X=x0+p;Y=y0}else if(p<w+h){X=x1;Y=y0+p-w}else if(p<2*w+h){X=x1-(p-w-h);Y=y1}else{X=x0;Y=y1-(p-2*w-h)}P.push([X,Y])}};
document.querySelectorAll('[data-holo]').forEach(c=>{const x=c.getContext('2d'),W=c.width,H=c.height,P=[];
 const modo=c.dataset.modo||(fallback==='scroll'?'scroll':'loop');
 rect(P,120,70,520,330,320);rect(P,140,90,500,310,220);rect(P,290,330,350,400,40);rect(P,220,400,420,415,80);
 for(let i=0;i<260;i++)P.push([150+Math.random()*340,100+Math.random()*200]);
 const sujo=P.map(()=>Math.random()<.45),gb=document.querySelector('[data-gb]');let prog=modo==='scroll'&&!red?0:1,vis=false;
 const cor=n=>getComputedStyle(root).getPropertyValue(n).trim();
 const desenha=t=>{x.clearRect(0,0,W,H);const ma=cor('--ma'),mb=cor('--mb');
  P.forEach((p,i)=>{const s=sujo[i]&&prog<1;x.globalAlpha=s?.5*(1-prog)+.15:.85;x.fillStyle=s?'#888':(i%2?ma:mb);
   x.beginPath();x.arc(p[0]+(s?Math.sin(t/700+i)*6*(1-prog):0),p[1]+(red?0:Math.sin(t/900+i)*1.2)-(s?prog*80:0),s?2.2:1.7,0,7);x.fill()});
  if(gb&&modo==='scroll')gb.textContent=Math.round(prog*42)};
 const loop=t=>{desenha(t);if(vis&&!red&&modo!=='static')requestAnimationFrame(loop)};
 if(modo==='scroll'&&!red)addEventListener('scroll',()=>{const r=c.closest('section,.hero')?.getBoundingClientRect();const h=(r?r.height:innerHeight)-innerHeight*.5;prog=Math.min(1,Math.max(0,-r.top/Math.max(h,1)));if(!vis||modo==='static')desenha(0)},{passive:true});
 new IntersectionObserver(e=>{vis=e[0].isIntersecting;if(vis)requestAnimationFrame(loop)}).observe(c);
 desenha(0);root.addEventListener('tema',()=>desenha(0))});
document.querySelectorAll('.card,.cmp-l,.os-card').forEach(e=>e.classList.add('reveal'));
const io=new IntersectionObserver(es=>es.forEach(e=>e.isIntersecting&&e.target.classList.add('on')));document.querySelectorAll('.reveal').forEach(e=>io.observe(e));
})();
