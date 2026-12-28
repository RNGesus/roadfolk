// One foreground tab, one navigation per observation. Don't mix diagnostics with timings.
const paths = ['gl', 'gpupipe', 'glpipe', 'hybrid'];
function schedule(suite) {
  const list = [];
  if (suite === 'batch') {
    for (let i = 0; i < 6; i++) {
      for (let j = 0; j < paths.length; j++) list.push(['full', paths[(i + j) % paths.length], i === 0]);
    }
  } else if (suite === 'play') {
    for (let i = 0; i < 4; i++) {
      for (const scene of ['map', 'walk']) {
        for (let j = 0; j < 3; j++) list.push([scene, paths[(i + j) % 3], i === 0]);
      }
    }
  } else throw Error('Expected series=batch or series=play');
  return list;
}

export function series(query, row) {
  const name = query.get('series');
  const plan = schedule(name);
  const key = 'bake/' + name;
  const rows = row ? JSON.parse(sessionStorage.getItem(key)) : [];
  if (row) {
    const [scene, path, warmup] = plan[rows.length];
    if (row.scene !== scene || row.path !== path || row.fallback || row.diagnostic ||
        !/AMD Radeon.*renoir/i.test(row.renderer) || row.renderer !== (rows[0]?.renderer ?? row.renderer) ||
        row.models !== (scene === 'full' ? 95 : 93) ||
        (scene !== 'full' && (row.walking !== (scene === 'walk') || !row.doneMs || !row.p95)) ||
        (!['gl', 'glpipe'].includes(path) && JSON.stringify(row.adapter) !== '["amd","gcn-5",false]')) {
      throw Error('Rejected run: ' + JSON.stringify(row));
    }
    rows.push({...row, warmup});
  }
  sessionStorage.setItem(key, JSON.stringify(rows));
  if (rows.length === plan.length) return rows;
  const [scene, path] = plan[rows.length];
  location.replace('?' + new URLSearchParams({series: name, scene, path, step: rows.length}));
  return null;
}
