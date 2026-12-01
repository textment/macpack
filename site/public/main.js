// 한국어가 기본, data-en 에 영어. 고른 언어는 localStorage 에 기억.
const els = document.querySelectorAll('[data-en]');
els.forEach(el => (el.dataset.ko = el.innerHTML));
const btn = document.getElementById('lang');

function setLang(lang) {
  els.forEach(el => (el.innerHTML = el.dataset[lang]));
  document.documentElement.lang = lang;
  btn.textContent = lang === 'ko' ? 'English' : '한국어';
  try { localStorage.setItem('lang', lang); } catch {}
}

let saved = null;
try { saved = localStorage.getItem('lang'); } catch {}
const lang = saved || (navigator.language.startsWith('ko') ? 'ko' : 'en');
if (lang !== 'ko') setLang(lang);
btn.onclick = () => setLang(document.documentElement.lang === 'ko' ? 'en' : 'ko');
document.getElementById('year').textContent = new Date().getFullYear();
