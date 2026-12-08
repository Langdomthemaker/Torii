// motionbgs.com — scraped listing, direct MP4 downloads (/dl/4k|hd/<id>/).
const { getText, decodeEntities } = require('../http');
const BASE = 'https://motionbgs.com';

function parse(html) {
  const items = [];
  const re = /<a title="([^"]*)" href=(\/[^ >]+)>([\s\S]{0,900}?)<\/a>/g;
  let m;
  while ((m = re.exec(html))) {
    const body = m[3];
    const img = body.match(/src=(\/i\/c\/364x205\/media\/(\d+)\/([^ >]+))/);
    if (!img) continue;
    const id = img[2];
    const file = img[3];
    const slug = file.replace(/\.(\d+x\d+\.)?jpg$/, '');
    const title = decodeEntities(m[1]).replace(/ live wallpaper$/i, '');
    const fmt = (body.match(/<span class=frm>\s*([^<]+)/) || [])[1];
    items.push({
      uid: `mb:${id}`,
      source: 'motionbgs',
      remoteId: id,
      title,
      type: 'video',
      thumb: BASE + img[1].replace('/364x205/', '/546x308/'),
      previewVideo: `${BASE}/media/${id}/${slug}.960x540.mp4`,
      page: BASE + m[2],
      quality: fmt ? fmt.trim() : '',
      tags: [],
    });
  }
  // de-dupe (the same card can appear in several rails)
  const seen = new Set();
  return items.filter(i => !seen.has(i.uid) && seen.add(i.uid));
}

async function list({ query = '', page = 1, tag = '' } = {}) {
  let url;
  if (tag) url = `${BASE}/tag:${encodeURIComponent(tag)}/${page > 1 ? page + '/' : ''}`;
  else if (query) {
    if (page === 1) url = `${BASE}/search?q=${encodeURIComponent(query)}`;
    else url = `${BASE}/tag:${encodeURIComponent(query.toLowerCase().trim().replace(/\s+/g, '-'))}/${page}/`;
  } else url = `${BASE}/${page > 1 ? page + '/' : ''}`;
  let res;
  try { res = await getText(url); } catch (e) {
    if (/HTTP 404/.test(e.message)) return { items: [], hasMore: false };
    throw e;
  }
  const items = parse(res.text);
  // Search that redirected to a tag page can paginate; plain search results cannot.
  const pageable = !query || /\/tag:/.test(res.url);
  return { items, hasMore: pageable && items.length >= 12 };
}

async function resolveDownload(item, { quality = 'hd' } = {}) {
  const order = quality === '4k' ? ['4k', 'hd'] : ['hd', '4k'];
  for (const q of order) {
    const url = `${BASE}/dl/${q}/${item.remoteId}/`;
    const head = await fetch(url, { method: 'HEAD', redirect: 'follow', headers: { 'User-Agent': require('../http').UA } }).catch(() => null);
    if (head && head.ok && /video/.test(head.headers.get('content-type') || '')) {
      return { url, headers: { Referer: item.page }, ext: 'mp4' };
    }
  }
  throw new Error('MotionBGs: no downloadable file found');
}

module.exports = { id: 'motionbgs', name: 'MotionBGs', list, resolveDownload };
