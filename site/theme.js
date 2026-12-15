document.documentElement.classList.add("js");
// Tema: segue o sistema; o botão (data-tema-toggle) troca e lembra a escolha.
(()=>{const r=document.documentElement,k='airy-tema',mq=matchMedia('(prefers-color-scheme:dark)');
const aplica=()=>{r.dataset.tema=localStorage.getItem(k)||(mq.matches?'escuro':'claro');r.dispatchEvent(new Event('tema'))};
aplica();mq.addEventListener('change',aplica);
addEventListener('DOMContentLoaded',()=>document.querySelectorAll('[data-tema-toggle]').forEach(b=>b.addEventListener('click',()=>{localStorage.setItem(k,r.dataset.tema==='escuro'?'claro':'escuro');aplica()})));})();
