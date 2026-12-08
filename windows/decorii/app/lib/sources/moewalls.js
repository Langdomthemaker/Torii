// moewalls.com — WordPress listing, download via go.moewalls.com/download.php?video=<token>.
const { getText, decodeEntities } = require('../http');
const BASE = 'https://moewalls.com';

function previewFromThumb(thumb) {
  // .../uploads/2026/11/<slug>-thumb-364x205.jpg -> .../uploads/preview/2026/<slug>-preview.webm
  const m = thumb.match(/\/uploads\/(\d{4})\/\d{2}\/(.+?)-thumb(?:-\d+x\d+)?\.\w+$/);
  return m ? `${BASE}/wp-content/uploads/preview/${m[1]}/${m[2]}-preview.webm` : '';
}

function parse(html) {
  const items = [];
  const re = /<article[^>]*class="([^"]*)"[\s\S]{0,400}?<a title="([^"]*)" class="g1-frame" href="([^"]+)"[\s\S]{0,300}?src="([^"]+)"/g;
  let m;
  while ((m = re.exec(html))) {
    const cls = m[1];
    const idm = cls.match(/post-(\d+)/);
    const res = (cls.match(/resolutions-(\d+x\d+)/) || [])[1] || '';
    const tags = [...cls.matchAll(/\btag-([a-z0-9-]+)/g)].map(t => t[1]).slice(0, 8);
    const thumb = m[4].replace(/-364x205(\.\w+)$/, '-728x410$1');
    items.push({
      uid: `mw:${idm ? idm[1] : m[3]}`,
      source: 'moewalls',
      remoteId: idm ? idm[1] : '',
      title: decodeEntities(m[2]).replace(/ live wallpaper$/i, ''),
      type: 'video',
      thumb,
      previewVideo: previewFromThumb(m[4]),
      page: m[3],
      quality: res === '3840x2160' ? '4K' : res ? res.replace('x', '×') : '',
      tags,
    });
  }
  const seen = new Set();
  return items.filter(i => !seen.has(i.uid) && seen.add(i.uid));
}

async function list({ query = '', page = 1 } = {}) {
  const p = page > 1 ? `/page/${page}/` : '/';
  const url = query ? `${BASE}${p}?s=${encodeURIComponent(query)}` : `${BASE}${p}`;
  let res;
  try { res = await getText(url); } catch (e) {
    if (/HTTP 404/.test(e.message)) return { items: [], hasMore: false };
    throw e;
  }
  const items = parse(res.text);
  return { items, hasMore: items.length >= 10 };
}

async function resolveDownload(item) {
  const { text } = await getText(item.page);
  const tok = (text.match(/id="moe-download"[^>]*data-url="([^"]+)"/) || [])[1];
  if (!tok) throw new Error('MoeWalls: download token not found');
  return {
    url: `https://go.moewalls.com/download.php?video=${tok}`,
    headers: { Referer: item.page },
    ext: 'mp4',
  };
}

module.exports = { id: 'moewalls', name: 'MoeWalls', list, resolveDownload };
