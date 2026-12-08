// Steam Workshop for Wallpaper Engine (appid 431960).
// Browse page is scraped for ids, details come from the public
// ISteamRemoteStorage/GetPublishedFileDetails endpoint (no API key needed).
// Files are fetched by the Steam client (subscribe) or steamcmd.
const { getText } = require('../http');
const APPID = 431960;

const SORTS = {
  trending: { browsesort: 'trend', days: '7' },
  popular: { browsesort: 'trend', days: '-1' },
  recent: { browsesort: 'mostrecent' },
  top: { browsesort: 'toprated' },
  subscribed: { browsesort: 'totaluniquesubscribers' },
};

function typeFromTags(tags) {
  const t = tags.map(x => x.toLowerCase());
  if (t.includes('video')) return 'video';
  if (t.includes('scene')) return 'scene';
  if (t.includes('web')) return 'web';
  if (t.includes('application')) return 'application';
  return 'scene';
}

async function details(ids) {
  if (!ids.length) return [];
  const body = new URLSearchParams({ itemcount: String(ids.length) });
  ids.forEach((id, i) => body.append(`publishedfileids[${i}]`, id));
  const res = await fetch('https://api.steampowered.com/ISteamRemoteStorage/GetPublishedFileDetails/v1/', {
    method: 'POST', body, signal: AbortSignal.timeout(20000),
  });
  const j = await res.json();
  return (j.response && j.response.publishedfiledetails) || [];
}

function toItem(d) {
  const tags = (d.tags || []).map(t => t.tag);
  const res = tags.find(t => /\d+\s*x\s*\d+/.test(t)) || '';
  return {
    uid: `ws:${d.publishedfileid}`,
    source: 'workshop',
    remoteId: d.publishedfileid,
    title: d.title || `Workshop ${d.publishedfileid}`,
    type: typeFromTags(tags),
    thumb: d.preview_url || '',
    previewVideo: '',
    page: `https://steamcommunity.com/sharedfiles/filedetails/?id=${d.publishedfileid}`,
    quality: res.replace(/\s/g, '').replace('3840x2160', '4K'),
    tags: tags.filter(t => !/^(wallpaper|everyone|\d+\s*x\s*\d+)$/i.test(t)),
    size: +d.file_size || 0,
    subs: d.lifetime_subscriptions || d.subscriptions || 0,
  };
}

async function list({ query = '', page = 1, sort = 'trending', kind = '' } = {}) {
  const p = new URLSearchParams({ appid: String(APPID), section: 'readytouseitems', p: String(page), ...(SORTS[sort] || SORTS.trending) });
  if (query) { p.set('searchtext', query); p.set('browsesort', 'textsearch'); }
  if (kind) p.append('requiredtags[]', kind[0].toUpperCase() + kind.slice(1));
  const { text } = await getText(`https://steamcommunity.com/workshop/browse/?${p}`);
  const ids = [];
  for (const m of text.matchAll(/filedetails\/\?id=(\d+)/g)) if (!ids.includes(m[1])) ids.push(m[1]);
  const items = (await details(ids)).filter(d => d.result === 1).map(toItem).filter(i => i.type !== 'application');
  return { items, hasMore: ids.length >= 20 };
}

module.exports = { id: 'workshop', name: 'Steam Workshop', APPID, list, details, toItem, typeFromTags };
