/* Yule Cat drawing kit. Plain script, no dependencies. window.YuleCat
   knit(rows, {scale, ghost, from})  chart rows to a knitted SVG string
   garment(name, {done, yarn, trim}) a garment, knitted up to `done` (0..1)
   cat.{stalk, face, paw, eyes}()    the cat, as SVG strings
   kid({cap, shawl, mitten, pose})   a cut-paper child
   scene({cat, kid, snow})           the 1200 x 675 farm at night
   Put data-yc="fn:arg" on an element and call YuleCat.fill() to draw into it. */
(function () {
  var W = 10, H = 9.2;
  var v = function (n) { return 'var(--' + n + ')'; };
  var YARN = { w: 'yarn-white', g: 'yarn-grey', b: 'yarn-brown', k: 'yarn-black', y: 'yarn-yellow', o: 'yarn-lichen', i: 'yarn-indigo', r: 'yarn-red', n: 'yarn-green', l: 'lamp' };

  function st(c, r) {
    var x = c * W, y = r * H, f = function (n) { return +n.toFixed(1); };
    return 'M' + f(x + .6) + ' ' + f(y) + 'l4.2 3.4v7.4l-4.2-3.4zM' + f(x + 9.4) + ' ' + f(y) + 'l-4.2 3.4v7.4l4.2-3.4z';
  }
  // rows: array of strings. '.' is empty. Letters are yarns.
  function knit(rows, o) {
    o = o || {};
    var n = rows.length, m = Math.max.apply(null, rows.map(function (r) { return r.length; }));
    var by = {}, ghost = '', from = o.from == null ? 0 : o.from;
    rows.forEach(function (row, r) {
      for (var c = 0; c < row.length; c++) {
        var ch = row[c]; if (ch === '.' || ch === ' ') continue;
        if (r < from) ghost += st(c, r); else by[ch] = (by[ch] || '') + st(c, r);
      }
    });
    var s = o.scale || 1, w = m * W, h = n * H + 2, body = '';
    if (ghost) body += '<path d="' + ghost + '" fill="none" stroke="' + v('line') + '" stroke-width="1"/>';
    Object.keys(by).forEach(function (k) { body += '<path d="' + by[k] + '" fill="' + v(YARN[k] || 'ink') + '"/>'; });
    if (o.needle && from > 0 && from < n) {
      var y = from * H;
      body += '<g stroke="' + v('driftwood-light') + '" stroke-width="4" stroke-linecap="round"><path d="M-14 ' + (y - 3) + 'L' + (w * .62) + ' ' + (y + 1) + '"/><path d="M' + (w + 14) + ' ' + (y - 5) + 'L' + (w * .4) + ' ' + (y + 1) + '"/></g>';
    }
    var pad = o.needle ? 18 : 0;
    return svg([-pad, -1, w + pad * 2, h + 2], body, (w + pad * 2) * s, (h + 2) * s, o.label);
  }
  function svg(vb, body, w, h, label) {
    return '<svg xmlns="http://www.w3.org/2000/svg" viewBox="' + vb.join(' ') + '" width="' + Math.round(w || vb[2]) + '" height="' + Math.round(h || vb[3]) + '" ' + (label ? 'role="img" aria-label="' + label + '"' : 'aria-hidden="true"') + '>' + body + '</svg>';
  }
  function grid(w, h, f) {
    var out = []; for (var y = 0; y < h; y++) { var s = ''; for (var x = 0; x < w; x++) s += f(x, y) || '.'; out.push(s); } return out;
  }

  /* Eight-petal rose, built from one petal and its mirrors. */
  function inRose(dx, dy, n) {
    var a = Math.min(Math.abs(dx), Math.abs(dy)), b = Math.max(Math.abs(dx), Math.abs(dy));
    return a >= Math.max(1, b - n) && a <= Math.min(n, b - 1);
  }
  function rose(n, a, b, dot) {
    var s = 4 * n + 1, c = 2 * n;
    return grid(s, s, function (x, y) {
      var dx = x - c, dy = y - c, ax = Math.abs(dx), ay = Math.abs(dy);
      if (inRose(dx, dy, n)) return ax > ay ? a : b;
      if (ax === ay && ax > n + 1 && ax <= 2 * n - 1) return dot;
      if ((dx === 0 && ay > n + 1 && ay < 2 * n) || (dy === 0 && ax > n + 1 && ax < 2 * n)) return dot;
      if (dx === 0 && dy === 0) return dot;
    });
  }
  var charts = {
    rose: rose(4, 'r', 'r', 'y'),
    'rose-insole': rose(4, 'r', 'i', 'w'),
    'rose-small': rose(2, 'w', 'w', 'r'),
    gables: [
      '...w.....w.....w...', '..wbw...wbw...wbw..', '.wbbbw.wbbbw.wbbbw.', 'wbbbbbwbbbbbwbbbbbw', 'nbbbbbnbbbbbnbbbbbn',
      'nblllbnbbbbbnblllbn', 'nblllbnbkkkbnblllbn', 'nbbbbbnbkkkbnbbbbbn', 'nbbbbbnbkkkbnbbbbbn'],
    ears: [
      'k...........k', 'kk.........kk', 'kkk.......kkk', 'kkkk.....kkkk', 'kkkkkkkkkkkkk', 'kkkkkkkkkkkkk',
      'kklllkkklllkk', 'kklklkkklklkk', 'kkklkkkkklkkk', 'kkkkkkkkkkkkk', '.kkkkkgkkkkk.', '..kkkkkkkkk..'],
    sheep: [
      '..............', '..wwwwwwww.k..', '.wwwwwwwwwkkkk', 'wwwwwwwwwwkkkk', 'wwwwwwwwwwkk..', 'wwwwwwwwwww...', '.wwwwwwwww....', '..k.k..k.k....', '..k.k..k.k....'],
    candle: ['...l...', '..ll...', '..lll..', '.llyll.', '.lyyyl.', '..lyl..', '...k...', '..www..', '..www..', '..www..', '..www..', '.ooooo.'],
    paw: ['...kk.kk...', '...kk.kk...', 'kk.kk.kk.kk', 'kk.......kk', 'kk..kkk..kk', '...kkkkk...', '..kkkkkkk..', '..kkkkkkk..', '...kk.kk...'],
    snow: ['....w....', '.w..w..w.', '..w.w.w..', '...www...', 'wwwwwwwww', '...www...', '..w.w.w..', '.w..w..w.', '....w....']
  };
  function band(name, width) { // repeatable borders
    var B = {
      teeth: ['k.......', 'kk.....k', 'kkk...kk', 'kkkk.kkk', 'kkkkkkkk'],
      yarn: ['i..i', '.ii.', '....', 'rrrr', '....', '.ii.', 'i..i'],
      ram: ['..www...', '.w...w..', '.w.w.w..', '.w.ww..w', 'w.....w.', '.wwwww..'],
      ears: ['k.....k...', 'kk...kk...', 'kkkkkkk...', 'klkkklk...', 'kkkkkkk...', '.kkkkk....']
    }[name];
    return B.map(function (r) { var s = ''; while (s.length < width) s += r; return s.slice(0, width); });
  }

  /* Garments: masks on the stitch grid. main and trim are yarn letters. */
  var G = {
    mitten: { w: 23, h: 28, f: function (x, y, a, t) {
      var body = x >= 6 && x <= 16 && y >= (x === 6 || x === 16 ? 4 : x === 7 || x === 15 ? 2 : x === 8 || x === 14 ? 1 : 0);
      var th = y >= 10 && y <= 18 && ((x >= 1 && x <= 5) || (x >= 17 && x <= 21));
      if (th) { var d = x < 6 ? x - 1 : 21 - x; th = y - 10 >= (d === 0 ? 1 : d === 4 ? 4 : d === 3 ? 1 : 0) && y <= 14 + d; }
      if (!body && !th) return;
      if (y >= 22) return y % 2 ? t : a;
      if (body && y >= 6 && y <= 14 && inRose(x - 11, y - 10, 2)) return t;
      return a;
    } },
    sock: { w: 24, h: 29, f: function (x, y, a, t) {
      var leg = x >= 3 && x <= 11 && y <= 20, foot = y >= 17 && y <= 26 && x >= 3 && x <= 21;
      if (foot && !leg) { if (y === 17 && x > 12) foot = false; if (y === 18 && x > 16) foot = false; if (y === 19 && x > 19) foot = false; if (y === 26 && (x < 6 || x > 19)) foot = false; if (y === 25 && (x < 4 || x > 20)) foot = false; }
      if (!leg && !foot) return;
      if (y < 5) return y % 2 ? t : a;
      if ((foot && x >= 17) || (x + (26 - y) < 9 && y > 17)) return t;
      return a;
    } },
    cap: { w: 26, h: 24, f: function (x, y, a, t) {
      var dx = x - 9, dome = y <= 13 && (dx * dx) / 90 + Math.pow(13 - y, 2) / 150 <= 1;
      if (dome) return y > 10 ? t : a;
      if (y === 1 && x > 8 && x <= 20) return a; if (y > 1 && y <= 9 && x >= 20 && x <= 21) return a;
      if (y > 9 && y <= 19 && x >= 18 && x <= 23) return y < 12 ? 'l' : ((x + 0) % 2 ? t : a);
    } },
    insole: { w: 23, h: 37, f: function (x, y, a, t) {
      var dx = x - 11, dy = y - 18, r = 10.6 - (dy > 4 ? 1.2 : 0); if (dx * dx / (r * r) + dy * dy / 335 > 1) return;
      if (inRose(dx, dy, 4)) return t; if (dx * dx / 85 + dy * dy / 270 > 1) return 'k';
      if (Math.abs(dy) > 10 && y % 3 === 0) return 'y';
      return a;
    } },
    shawl: { w: 35, h: 18, f: function (x, y, a, t) { var d = Math.abs(x - 17) + y; if (d > 17) return; if (d > 15) return 'k'; if (d > 12) return t; if (d === 11 || d === 9) return 'w'; return a; } }
  };
  var LABEL = { mitten: 'two-thumbed mitten', sock: 'sock', cap: 'tail cap', insole: 'shoe insole with rose', shawl: 'shawl' };
  function garment(name, o) {
    o = o || {}; var g = G[name], a = o.yarn || 'r', t = o.trim || 'w';
    var rows = grid(g.w, g.h, function (x, y) { return g.f(x, y, a, t); });
    var used = rows.length, done = o.done == null ? 1 : o.done;
    return knit(rows, { scale: o.scale || .5, from: Math.round(used * (1 - done)), needle: o.needle !== false && done > 0 && done < 1, label: LABEL[name] + (done < 1 ? ', ' + Math.round(done * 100) + ' percent knitted' : '') });
  }

  /* The cat. One flat black shape, lamp-coloured eyes, needle whiskers. */
  var STALK = 'M22 96C8 58 40 30 62 54C44 60 46 92 60 116C74 140 92 146 116 140C160 112 218 128 268 134C304 104 352 92 392 116L424 128L428 74L462 104L486 104L512 70L522 126C538 138 552 156 556 176L546 192C530 206 500 214 470 210C456 224 448 240 450 258L470 316L500 324L506 342H438L404 256L390 262L372 316L394 326L398 342H338L334 250C300 262 262 260 232 246L238 290L262 324L268 342H206L170 262L152 284L134 316L156 326L160 342H94L96 280C78 238 74 196 84 166C52 160 32 128 22 96Z';
  function eye(cx, cy, w, h, slit, tilt) {
    return '<g transform="translate(' + cx + ' ' + cy + ') rotate(' + (tilt || 0) + ')"><path d="M' + (-w) + ' 0Q0 ' + (-h * 2) + ' ' + w + ' 0Q0 ' + (h * 2) + ' ' + (-w) + ' 0Z" fill="' + v('lamp') + '"/><path transform="rotate(' + (-(tilt || 0)) + ')" d="M0 ' + (-h) + 'Q' + slit + ' 0 0 ' + h + 'Q' + (-slit) + ' 0 0 ' + (-h) + 'Z" fill="' + v('cat') + '"/></g>';
  }
  function whisk(d, w) { return '<path d="' + d + '" fill="none" stroke="' + v('yarn-white') + '" stroke-width="' + (w || 2) + '" stroke-linecap="round"/>'; }
  var FACE = 'M34 330L46 262L18 244L44 222L22 188L48 172L62 16L150 104C182 96 218 96 250 104L338 16L352 172L378 188L356 222L382 244L354 262L366 330Z';
  var cat = {
    stalkBody: function () {
      return '<path d="' + STALK + '" fill="' + v('cat') + '"/><path d="M372 128C384 150 384 190 372 222M116 150C140 176 146 214 134 246" fill="none" stroke="' + v('cat-fold') + '" stroke-width="5"/><path d="M438 96L442 122L456 112Z" fill="' + v('cat-fold') + '"/>'
        + eye(478, 150, 15, 11, 7, 12) + eye(526, 152, 13, 10, 6, -14) + whisk('M534 180L588 168M534 184L590 188M530 188L582 206') ;
    },
    stalk: function (w) { return svg([0, 20, 600, 330], cat.stalkBody(), w || 600, (w || 600) * .55, 'the Yule Cat stalking'); },
    faceBody: function (open) {
      open = open == null ? 1 : open;
      return '<path d="' + FACE + '" fill="' + v('cat') + '"/><path d="M76 66L82 136L128 112ZM324 66L318 136L272 112Z" fill="' + v('cat-fold') + '"/>'
        + (open ? eye(128, 196, 44, 32 * open, 20, 14) + eye(272, 196, 44, 32 * open, 20, -14) : '')
        + '<path d="M182 244H218L200 262Z" fill="' + v('yarn-grey') + '"/><path d="M200 262V278M200 278Q176 300 152 284M200 278Q224 300 248 284" fill="none" stroke="' + v('cat-fold') + '" stroke-width="5"/>'
        + whisk('M148 258L-24 226M146 268L-30 270M148 278L-18 314M252 258L424 226M254 268L430 270M252 278L418 314', 3);
    },
    face: function (w, open) { return svg([-34, 6, 468, 326], cat.faceBody(open), w || 468, (w || 468) * .697, 'the Yule Cat, face on'); },
    pawBody: function () {
      return '<path d="M40 0H150L158 120C186 128 196 150 190 176L178 206L164 182L150 214L132 186L112 220L92 186L74 212L60 182L42 204L28 172C22 146 32 128 50 120Z" fill="' + v('cat') + '"/><path d="M84 150V178M112 150V182M140 150V178" stroke="' + v('cat-fold') + '" stroke-width="5"/>'
        + whisk('M42 204L36 226M74 212L70 236M112 220V246M150 214L154 238M178 206L186 228', 6);
    },
    paw: function (w) { return svg([10, 0, 200, 250], cat.pawBody(), w || 200, (w || 200) * 1.25, 'a paw reaching down'); },
    eyes: function (w, open) { open = open || 1; return svg([70, 120, 260, 150], eye(128, 196, 44, 32 * open, 20, 14) + eye(272, 196, 44, 32 * open, 20, -14), w || 260, (w || 260) * .577, 'two eyes in the dark'); }
  };

  /* Cut-paper child, 120 x 200. Everything undyed except what is new. */
  function kidBody(o) {
    o = o || {}; var d = v('yarn-grey'), cap = o.cap ? v('yarn-' + o.cap) : v('yarn-brown'), sh = o.shawl ? v('yarn-' + o.shawl) : v('yarn-brown'), m = o.mitten ? v('yarn-' + o.mitten) : v('skin'), so = o.sock ? v('yarn-' + o.sock) : v('yarn-black');
    var lift = o.pose === 'lantern', kn = o.pose === 'knit';
    var s = '<path d="M46 150V184M72 150V184" stroke="' + so + '" stroke-width="13"/><path d="M34 196V186Q46 176 56 186V196ZM64 196V186Q74 176 86 186V196Z" fill="' + v('driftwood') + '"/>';
    s += '<path d="M44 84H76L98 162Q60 172 22 162Z" fill="' + d + '"/><path d="M26 148Q60 158 94 148L97 158Q60 169 23 158Z" fill="' + v('yarn-brown') + '"/>';
    if (lift) s += '<path d="M72 96L104 78" stroke="' + d + '" stroke-width="13" stroke-linecap="round"/><path d="M46 98L30 128" stroke="' + d + '" stroke-width="13" stroke-linecap="round"/><circle cx="28" cy="133" r="8.5" fill="' + m + '"/><path d="M110 76V88" stroke="' + v('yarn-black') + '" stroke-width="2"/><path d="M101 88H119L122 112H98Z" fill="' + v('lamp') + '"/><path d="M99 85H121V90H99ZM96 111H124V116H96Z" fill="' + v('yarn-black') + '"/><circle cx="108" cy="75" r="8.5" fill="' + m + '"/>';
    else if (kn) s += '<path d="M46 98L34 118L54 126M74 98L86 118L66 126" fill="none" stroke="' + d + '" stroke-width="13" stroke-linecap="round" stroke-linejoin="round"/>' + '<path d="M50 126H70V146H50Z" fill="' + v('yarn-red') + '"/><path d="M36 112L74 130M84 112L46 130" stroke="' + v('driftwood-light') + '" stroke-width="3" stroke-linecap="round"/><circle cx="53" cy="126" r="7.5" fill="' + m + '"/><circle cx="67" cy="126" r="7.5" fill="' + m + '"/><path d="M70 144Q100 150 98 178T112 190" fill="none" stroke="' + v('yarn-red') + '" stroke-width="2.5"/><circle cx="112" cy="188" r="9" fill="' + v('yarn-red') + '"/>';
    else s += '<path d="M46 98L28 130M74 98L92 130" stroke="' + d + '" stroke-width="13" stroke-linecap="round"/><circle cx="26" cy="136" r="8.5" fill="' + m + '"/><circle cx="94" cy="136" r="8.5" fill="' + m + '"/>';
    s += '<path d="M53 78H67V90H53Z" fill="' + v('skin') + '"/><path d="M26 112Q30 90 50 84L60 94L70 84Q90 90 94 112Q76 110 60 124Q44 110 26 112Z" fill="' + sh + '"/><path d="M60 94L50 114M27 108Q46 106 60 119Q74 106 93 108" fill="none" stroke="' + v('yarn-white') + '" stroke-width="2.5"/>';
    s += '<path d="M36 50V74Q34 90 42 96Q48 88 46 74V50ZM84 50V74Q86 90 78 96Q72 88 74 74V50Z" fill="' + v(o.hair || 'driftwood-light') + '"/><path d="M39 52H81Q83 76 60 83Q37 76 39 52Z" fill="' + v('skin') + '"/><circle cx="46" cy="68" r="4" fill="' + v('yarn-lichen') + '" fill-opacity=".4"/><circle cx="74" cy="68" r="4" fill="' + v('yarn-lichen') + '" fill-opacity=".4"/><circle cx="52" cy="61" r="2.6" fill="' + v('yarn-black') + '"/><circle cx="68" cy="61" r="2.6" fill="' + v('yarn-black') + '"/><path d="M57 72H63" stroke="' + v('yarn-black') + '" stroke-width="2.2" stroke-linecap="round"/>';
    s += '<path d="M35 52Q36 26 60 26Q84 26 85 52Q60 42 35 52Z" fill="' + cap + '"/><path d="M62 28Q94 22 94 52" fill="none" stroke="' + cap + '" stroke-width="5"/><path d="M89 50H99L102 74H86Z" fill="' + cap + '"/><path d="M89 50H99V55H89Z" fill="' + v('lamp') + '"/>';
    return s;
  }
  function kid(o) { o = o || {}; var w = o.width || 120; return svg([10, 18, 120, 182], kidBody(o), w, w * 1.517, 'child in ' + ['cap', 'shawl', 'mitten', 'sock'].filter(function (k) { return o[k]; }).map(function (k) { return 'a new ' + o[k] + ' ' + k; }).join(' and ')); }

  function gable(x, y, w, h, lit) { // farm front, x = left, y = ground
    var t = y - h, m = x + w / 2, e = y - h * .52, s = '<path d="M' + x + ' ' + y + 'V' + e + 'L' + m + ' ' + t + 'L' + (x + w) + ' ' + e + 'V' + y + 'Z" fill="' + v('driftwood') + '"/>';
    for (var i = 1; i < 6; i++) { var px = x + w * i / 6, py = e - (h * .48) * (1 - Math.abs(px - m) / (w / 2)); s += '<path d="M' + px + ' ' + y + 'V' + (py + 8) + '" stroke="' + v('yarn-black') + '" stroke-opacity=".35" stroke-width="2"/>'; }
    s += '<path d="M' + (x - 9) + ' ' + (e + 7) + 'L' + m + ' ' + (t - 5) + 'L' + (x + w + 9) + ' ' + (e + 7) + '" fill="none" stroke="' + v('snow') + '" stroke-width="9"/>';
    if (lit === 'window') s += '<path d="M' + (m - 13) + ' ' + (e - 2) + 'h26v28h-26z" fill="' + v('lamp') + '"/><path d="M' + m + ' ' + (e - 2) + 'v28M' + (m - 13) + ' ' + (e + 12) + 'h26" stroke="' + v('driftwood') + '" stroke-width="3"/>';
    if (lit === 'door') s += '<path d="M' + (m - 15) + ' ' + y + 'v-52h30v52z" fill="' + v('yarn-black') + '"/>';
    return s;
  }
  function flakes(n, w, h) { // snow falls as single stitches
    var s = '', q = 7; for (var i = 0; i < n; i++) { q = (q * 16807) % 2147483647; var x = q % w; q = (q * 16807) % 2147483647; var y = q % h, k = .7 + (q % 7) / 9; s += '<g transform="translate(' + x + ' ' + y + ') scale(' + k.toFixed(2) + ')"><path d="' + st(0, 0) + '"/></g>'; }
    return '<g fill="' + v('snow') + '">' + s + '</g>';
  }
  function scene(o) {
    o = o || {}; var s = '<path d="M0 0H1200V675H0Z" fill="' + v('night') + '"/>';
    s += '<path d="M0 372L120 268L210 330L340 214L470 350L560 300L700 392L1200 340V675H0Z" fill="' + v('night-far') + '"/><path d="M340 214L386 262L352 258L330 284L300 250ZM120 268L152 290L126 296L98 288Z" fill="' + v('snow-shade') + '"/>';
    if (o.cat !== false) s += '<circle cx="884" cy="236" r="206" fill="' + v('snow-shade') + '"/><g transform="translate(640 66) scale(1.22)">' + cat.faceBody(o.open) + '</g>';
    s += '<path d="M0 436L180 396L420 430L620 384L820 410L1010 380L1200 420V675H0Z" fill="' + v('snow-shade') + '"/>';
    s += '<path d="M150 548C150 470 176 440 214 434L500 430C560 440 588 480 596 548Z" fill="' + v('turf') + '"/><path d="M170 462C190 430 210 420 240 418L490 416C530 420 560 440 574 470C540 446 500 452 470 446L250 448C220 446 190 446 170 462Z" fill="' + v('snow') + '"/>';
    s += gable(196, 552, 108, 176, 'window') + gable(318, 552, 118, 196, 'door') + gable(450, 552, 108, 176, 'window');
    s += '<path d="M0 556C220 520 420 562 640 544S1020 520 1200 560V675H0Z" fill="' + v('snow') + '"/>';
    s += '<g fill="' + v('snow-shade') + '">'; for (var i = 0; i < 9; i++) s += '<ellipse cx="' + (430 + i * 38) + '" cy="' + (572 + i * 4 + (i % 2) * 9) + '" rx="8" ry="4"/>'; s += '</g>';
    if (o.kid !== false) s += '<g transform="translate(' + (o.kidX || 772) + ' 452) scale(.86)">' + kidBody({ mitten: 'red', pose: 'lantern' }) + '</g>';
    if (o.snow !== false) s += flakes(70, 1190, 660);
    return svg([0, 0, 1200, 675], s, o.width || 1200, (o.width || 1200) * .5625, 'a turf farm at night with the Yule Cat behind the hill');
  }
  function mark(w) { return svg([18, 10, 364, 250], '<path d="M40 250V130L62 16L150 104H250L338 16L360 130V250Z" fill="' + v('cat') + '"/>' + eye(128, 176, 40, 27, 16, 0) + eye(272, 176, 40, 27, 16, 0), w || 364, (w || 364) * .687, 'gables that are ears'); }

  var api = window.YuleCat = { knit: knit, charts: charts, band: band, garment: garment, garments: Object.keys(G), cat: cat, kid: kid, scene: scene, mark: mark, eye: eye, svg: svg,
    fill: function (root) {
      (root || document).querySelectorAll('[data-yc]').forEach(function (el) {
        var p = el.getAttribute('data-yc').split(':'), o = el.dataset.o ? JSON.parse(el.dataset.o) : {};
        el.innerHTML = p[0] === 'chart' ? knit(charts[p[1]], o) : p[0] === 'band' ? knit(band(p[1], +p[2]), o) : p[0] === 'garment' ? garment(p[1], o) : p[0] === 'cat' ? cat[p[1]](o.width, o.open) : p[0] === 'kid' ? kid(o) : p[0] === 'mark' ? mark(o.width) : scene(o);
      });
    } };
})();
