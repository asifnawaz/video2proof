// Small 2D films that people really make, and the same kinds with one fault planted in each. make.mjs records them.
// draw(c, t, tag, S) draws the frame at t seconds on a canvas context c; tag(id) names what comes next; S.size is the frame.
const cl = (x) => Math.max(0, Math.min(1, x));
const ease = (x) => 1 - Math.pow(1 - cl(x), 3);
const back = (x) => {
  x = cl(x);
  const c = 1.70158;
  return 1 + (c + 1) * Math.pow(x - 1, 3) + c * Math.pow(x - 1, 2);
};
const V = [1080, 1920],
  H = [1920, 1080];
const F = '"Sample Sans", sans-serif',
  FS = '"Sample Serif", serif',
  FM = '"Sample Mono", monospace';
/** The whole frame in one colour. */
const bg0 = (c, S, colour) => {
  S.tag('bg');
  c.fillStyle = colour;
  c.fillRect(0, 0, S.size[0], S.size[1]);
};

/** No check may say FAIL. */
export const good = {
  wordpop: {
    size: V,
    dur: 3,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#101820');
      c.font = '800 88px ' + F;
      const words = ['Make', 'every', 'second', 'count', 'today'];
      let x = 120,
        y = 800;
      words.forEach((w, i) => {
        const a = (t - 0.2 - i * 0.3) / 0.25;
        const wd = c.measureText(w).width;
        if (x + wd > 980) {
          x = 120;
          y += 120;
        }
        if (a > 0) {
          const s = back(a);
          c.save();
          c.translate(x + wd / 2, y - 30);
          c.scale(s, s);
          tag('w' + i);
          c.fillStyle = i == 2 ? '#ffd400' : '#fff';
          c.fillText(w, -wd / 2, 30);
          c.restore();
        }
        x += wd + 26;
      });
    },
  },
  karaoke_pill: {
    size: V,
    dur: 3,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#203040');
      c.font = '800 72px ' + F;
      const words = ['This', 'is', 'how', 'it', 'works'];
      let x = 110;
      const act = Math.floor(t / 0.6);
      words.forEach((w, i) => {
        const wd = c.measureText(w).width;
        if (i === act) {
          tag('pill');
          c.fillStyle = '#ffd400';
          c.beginPath();
          c.roundRect(x - 14, 1000, wd + 28, 100, 20);
          c.fill();
        }
        tag('k' + i);
        c.fillStyle = i === act ? '#111' : '#fff';
        c.fillText(w, x, 1075);
        x += wd + 24;
      });
    },
  },
  karaoke_wipe: {
    size: V,
    dur: 2,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#1b1b2b');
      c.font = '800 72px ' + F;
      const s = 'Sing along with me';
      const wd = c.measureText(s).width,
        x = (1080 - wd) / 2;
      tag('base');
      c.fillStyle = '#fff';
      c.fillText(s, x, 1000);
      c.save();
      c.beginPath();
      c.rect(x, 900, (wd * t) / 2, 140);
      c.clip();
      tag('hi');
      c.fillStyle = '#ffd400';
      c.fillText(s, x, 1000);
      c.restore();
    },
  },
  mask_title: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#0b132b');
      c.font = '700 140px ' + FS;
      const lines = ['The long', 'way home'];
      lines.forEach((l, i) => {
        const p = ease((t - 0.1 - i * 0.15) / 0.7),
          q = ease((t - 2.3 - i * 0.1) / 0.5);
        c.save();
        c.beginPath();
        c.rect(150, 300 + i * 180, 1600, 170);
        c.clip();
        tag('l' + i);
        c.fillStyle = '#fff';
        c.fillText(l, 160, 440 + i * 180 + 180 * (1 - p) - 190 * q);
        c.restore();
      });
    },
  },
  lower_third: {
    size: H,
    dur: 4,
    profile: 'wide',
    draw(c, t, tag, S) {
      const g = c.createLinearGradient(0, 0, 0, 1080);
      g.addColorStop(0, '#7fb2d9');
      g.addColorStop(1, '#35543a');
      c.fillStyle = g;
      c.fillRect(0, 0, 1920, 1080);
      const p = ease((t - 0.3) / 0.6) - ease((t - 3.2) / 0.5);
      c.save();
      c.globalAlpha = p;
      c.translate(-300 * (1 - p), 0);
      tag('bar');
      c.fillStyle = 'rgba(10,20,40,0.82)';
      c.fillRect(120, 800, 760, 160);
      tag('accent');
      c.fillStyle = '#ff5a36';
      c.fillRect(120, 800, 12, 160);
      tag('name');
      c.fillStyle = '#fff';
      c.font = '700 60px ' + F;
      c.fillText('The night ferry', 160, 870);
      tag('role');
      c.fillStyle = '#d7e0ee';
      c.font = '400 34px ' + F;
      c.fillText('A film about small harbours', 160, 930);
      c.restore();
    },
  },
  pip: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#24303c');
      tag('main');
      c.fillStyle = '#4f7a5a';
      c.fillRect(0, 600, 1920, 480);
      tag('t');
      c.fillStyle = '#fff';
      c.font = '700 80px ' + F;
      c.fillText('Setting up the tripod', 130, 200);
      const p = back((t - 0.4) / 0.5);
      if (t > 0.4) {
        c.save();
        c.translate(1540, 820);
        c.scale(p, p);
        c.shadowColor = 'rgba(0,0,0,.5)';
        c.shadowBlur = 40;
        c.shadowOffsetY = 12;
        tag('pipcard');
        c.fillStyle = '#fff';
        c.beginPath();
        c.roundRect(-270, -160, 540, 320, 28);
        c.fill();
        c.shadowColor = 'transparent';
        c.beginPath();
        c.roundRect(-262, -152, 524, 304, 22);
        c.clip();
        tag('pipbg');
        c.fillStyle = '#c98b5e';
        c.fillRect(-262, -152, 524, 304);
        tag('face');
        c.fillStyle = '#6b3f22';
        c.beginPath();
        c.arc(0, 30, 90, 0, 7);
        c.fill();
        tag('live');
        c.fillStyle = '#b00020';
        c.fillRect(-250, -140, 110, 44);
        tag('livet');
        c.fillStyle = '#fff';
        c.font = '700 28px ' + F;
        c.fillText('LIVE', -236, -108);
        c.restore();
      }
    },
  },
  crossfade: {
    size: H,
    dur: 4,
    profile: 'wide',
    draw(c, t, tag, S) {
      const k = cl((t - 1.6) / 0.8);
      const scene = (col, s, a, id) => {
        if (a <= 0) return;
        c.save();
        c.globalAlpha = a;
        tag(id + 'bg');
        c.fillStyle = col;
        c.fillRect(0, 0, 1920, 1080);
        tag(id);
        c.fillStyle = '#fff';
        c.font = '700 120px ' + F;
        c.textAlign = 'center';
        c.fillText(s, 960, 580);
        c.restore();
      };
      scene('#7a1f3d', 'Winter in the north', 1, 'a');
      scene('#14506b', 'Summer by the sea', k, 'b');
    },
  },
  crossfade_both: {
    size: H,
    dur: 4,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#14213d');
      const k = cl((t - 1.5) / 1);
      c.font = '700 110px ' + F;
      c.textAlign = 'center';
      c.fillStyle = '#fff';
      if (k < 1) {
        c.globalAlpha = 1 - k;
        tag('a');
        c.fillText('First, the plan', 960, 560);
      }
      if (k > 0) {
        c.globalAlpha = k;
        tag('b');
        c.fillText('Then the work', 960, 560);
      }
    },
  },
  split: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      const p = ease(t / 0.8);
      const half = (x, col, s, id, dx) => {
        c.save();
        c.beginPath();
        c.rect(x, 0, 960, 1080);
        c.clip();
        tag(id + 'b');
        c.fillStyle = col;
        c.fillRect(x, 0, 960, 1080);
        tag(id);
        c.fillStyle = '#fff';
        c.font = '800 110px ' + F;
        c.textAlign = 'center';
        c.fillText(s, x + 480 + dx * (1 - p), 560);
        c.restore();
      };
      half(0, '#8c2f39', 'Before', 'l', -700);
      half(960, '#1f5f8b', 'After', 'r', 700);
      tag('div');
      c.fillStyle = '#fff';
      c.fillRect(956, 0, 8, 1080);
    },
  },
  wipe_compare: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      const x = 960 + 500 * Math.sin(t * 2);
      c.font = '800 130px ' + F;
      c.textAlign = 'center';
      c.save();
      c.beginPath();
      c.rect(0, 0, x, 1080);
      c.clip();
      tag('ab');
      c.fillStyle = '#eee';
      c.fillRect(0, 0, 1920, 1080);
      tag('a');
      c.fillStyle = '#222';
      c.fillText('Old layout here', 960, 560);
      c.restore();
      c.save();
      c.beginPath();
      c.rect(x, 0, 1920 - x, 1080);
      c.clip();
      tag('bb');
      c.fillStyle = '#123';
      c.fillRect(0, 0, 1920, 1080);
      tag('b');
      c.fillStyle = '#fff';
      c.fillText('New layout now', 960, 560);
      c.restore();
      tag('h');
      c.fillStyle = '#f60';
      c.fillRect(x - 4, 0, 8, 1080);
    },
  },
  glow: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#05060f');
      c.textAlign = 'center';
      c.font = '900 170px ' + F;
      for (const b of [60, 30, 12]) {
        c.shadowColor = '#ff2bd6';
        c.shadowBlur = b * (1 + 0.2 * Math.sin(t * 5));
        tag('neon');
        c.fillStyle = '#ffe6fb';
        c.fillText('OPEN LATE', 960, 500);
      }
      c.shadowBlur = 0;
      c.shadowColor = 'transparent';
      for (let i = 12; i > 0; i--) {
        tag('ex');
        c.fillStyle = '#7a1430';
        c.fillText('RETRO', 960 + i, 760 + i);
      }
      c.fillStyle = '#ffd166';
      c.fillText('RETRO', 960, 760);
    },
  },
  stroke_caption: {
    size: V,
    dur: 2,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#f4f1e8');
      tag('sun');
      c.fillStyle = '#ffffff';
      c.beginPath();
      c.arc(540, 700, 300 + 20 * t, 0, 7);
      c.fill();
      c.font = '900 90px ' + F;
      c.textAlign = 'center';
      c.lineJoin = 'round';
      tag('cap');
      c.lineWidth = 18;
      c.strokeStyle = '#000';
      c.strokeText('WAIT FOR IT', 540, 900);
      c.fillStyle = '#fff';
      c.fillText('WAIT FOR IT', 540, 900);
    },
  },
  drop_shadow_dup: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#e9e4d8');
      c.font = '900 150px ' + F;
      tag('t');
      c.fillStyle = 'rgba(0,0,0,.25)';
      c.fillText('Paper', 300 + 3 * t, 508);
      c.fillStyle = '#c0392b';
      c.fillText('Paper', 290 + 3 * t, 500);
    },
  },
  rgb_split: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#000');
      c.font = '900 150px ' + F;
      c.globalCompositeOperation = 'lighter';
      const d = 6 + 4 * Math.sin(t * 20);
      c.fillStyle = '#ff0000';
      c.fillText('GLITCH', 500 - d, 560);
      c.fillStyle = '#00ff00';
      c.fillText('GLITCH', 500, 560);
      c.fillStyle = '#0000ff';
      c.fillText('GLITCH', 500 + d, 560);
    },
  },
  reels_ui: {
    size: V,
    dur: 4,
    profile: 'vertical',
    draw(c, t, tag, S) {
      const g = c.createLinearGradient(0, 0, 0, 1920);
      g.addColorStop(0, '#20123a');
      g.addColorStop(1, '#3a1f5c');
      c.fillStyle = g;
      c.fillRect(0, 0, 1080, 1920);
      c.font = '800 84px ' + F;
      c.fillStyle = '#fff';
      tag('hook');
      c.fillText('Three knots', 120, 400);
      c.fillText('you will use', 120, 510);
      const n = ['Bowline', 'Figure eight', 'Clove hitch'];
      n.forEach((s, i) => {
        const p = ease((t - 0.6 - i * 0.5) / 0.5);
        if (p > 0) {
          c.globalAlpha = p;
          tag('row' + i);
          c.fillStyle = '#ffffff22';
          c.beginPath();
          c.roundRect(120 + 80 * (1 - p), 640 + i * 170, 800, 140, 24);
          c.fill();
          tag('rt' + i);
          c.fillStyle = '#fff';
          c.font = '600 54px ' + F;
          c.fillText(s, 160 + 80 * (1 - p), 730 + i * 170);
          c.globalAlpha = 1;
        }
      });
    },
  },
  handheld: {
    size: H,
    dur: 4,
    profile: 'wide',
    draw(c, t, tag, S) {
      c.save();
      c.translate(960, 540);
      c.rotate(0.006 * Math.sin(t * 3.1));
      c.scale(1.05, 1.05);
      c.translate(-960 + 9 * Math.sin(t * 2.3) + 4 * Math.sin(t * 7), -540 + 7 * Math.cos(t * 2.9));
      c.fillStyle = '#6aa0c8';
      c.fillRect(-60, -60, 2040, 1200);
      tag('hill');
      c.fillStyle = '#2f5d3a';
      c.beginPath();
      c.moveTo(-60, 800);
      c.quadraticCurveTo(900, 500, 1980, 820);
      c.lineTo(1980, 1140);
      c.lineTo(-60, 1140);
      c.fill();
      tag('sign');
      c.fillStyle = '#4a2c17';
      c.fillRect(700, 500, 520, 160);
      tag('signt');
      c.fillStyle = '#fff';
      c.font = '700 80px ' + F;
      c.textAlign = 'center';
      c.fillText('Trail 14', 960, 605);
      c.restore();
    },
  },
  odometer: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#111827');
      const v = 4096 * ease(t / 2.2);
      c.font = '800 200px ' + FM;
      c.fillStyle = '#fff';
      for (let d = 0; d < 4; d++) {
        const u = v / Math.pow(10, 3 - d);
        const f = d === 3 ? u % 10 : (Math.floor(u) % 10) + Math.max(0, ((u % 1) - 0.9) * 10);
        const x = 560 + d * 200;
        c.save();
        c.beginPath();
        c.rect(x, 400, 190, 240);
        c.clip();
        for (let k = 0; k <= 10; k++) {
          tag('d' + d + '_' + k);
          c.fillText(String(k % 10), x + 30, 590 + (k - f) * 240);
        }
        c.restore();
      }
      tag('u');
      c.font = '500 60px ' + F;
      c.fillText('steps a day', 560, 740);
    },
  },
  chart: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#fbfaf7');
      c.fillStyle = '#222';
      c.font = '700 64px ' + F;
      tag('h');
      c.fillText('Rain by month', 140, 160);
      [30, 62, 85, 54, 40].forEach((v, i) => {
        const p = ease((t - 0.2 - i * 0.12) / 0.8),
          h = v * 7 * p,
          x = 240 + i * 300;
        tag('b' + i);
        c.fillStyle = '#1d6fa5';
        c.fillRect(x, 900 - h, 180, h);
        c.textAlign = 'center';
        c.fillStyle = '#222';
        c.font = '500 40px ' + F;
        tag('v' + i);
        c.fillText(String(Math.round(v * p)), x + 90, 885 - h);
        tag('m' + i);
        c.fillText(['Jan', 'Feb', 'Mar', 'Apr', 'May'][i], x + 90, 960);
      });
      c.save();
      c.translate(170, 560);
      c.rotate(-Math.PI / 2);
      c.font = '500 34px ' + F;
      tag('ax');
      c.fillText('millimetres', 0, 0);
      c.restore();
    },
  },
  fastcuts: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      const i = Math.floor(t / 0.5 + 1e-6);
      const W = ['RUN', 'JUMP', 'CLIMB', 'SWIM', 'RIDE', 'REST'];
      const C = ['#8a1c1c', '#7a3b12', '#1f5c3a', '#174b7a', '#4b2a7a', '#2c3440'];
      bg0(c, S, C[i]);
      c.fillStyle = '#fff';
      c.font = '900 300px ' + F;
      c.textAlign = 'center';
      const u = t - i * 0.5;
      c.save();
      c.translate(960, 560);
      c.scale(1 + 0.06 * u, 1 + 0.06 * u);
      tag('w');
      c.fillText(W[i], 0, 100);
      c.restore();
    },
  },
  typewriter: {
    size: H,
    dur: 4,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#0d1117');
      const s = 'npm create video';
      const n = Math.floor(t * 8);
      c.font = '500 80px ' + FM;
      tag('p');
      c.fillStyle = '#3fb950';
      c.fillText('$', 200, 560);
      tag('typed');
      c.fillStyle = '#e6edf3';
      const u = s.slice(0, n);
      c.fillText(u, 280, 560);
      if (Math.floor(t * 2) % 2 === 0) {
        tag('cur');
        c.fillRect(284 + c.measureText(u).width, 495, 40, 82);
      }
    },
  },
  letters: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#ff7a59');
      c.font = 'italic 900 180px ' + FS;
      const s = 'AVALANCHE To';
      let x = 220;
      [...s].forEach((ch, i) => {
        const p = back((t - 0.1 - i * 0.05) / 0.5),
          w = c.measureText(ch).width - 8;
        if (p !== 0 && t > 0.1 + i * 0.05) {
          c.save();
          c.translate(x + w / 2, 580 - 26 * Math.sin(t * 4 - i * 0.5) * cl((t - 1) / 0.5));
          c.rotate((1 - p) * 0.6);
          tag('c' + i);
          c.fillStyle = '#1a1a1a';
          c.globalAlpha = cl(p);
          c.fillText(ch, -w / 2, 0);
          c.restore();
        }
        x += w;
      });
    },
  },
  photo_scrim: {
    size: V,
    dur: 2,
    profile: 'vertical',
    draw(c, t, tag, S) {
      tag('photo');
      c.drawImage(S.pic, -20 * t, 0, 1140, 1920);
      const g = c.createLinearGradient(0, 700, 0, 1920);
      g.addColorStop(0, 'rgba(0,0,0,0)');
      g.addColorStop(1, 'rgba(0,0,0,.95)');
      tag('scrim');
      c.fillStyle = g;
      c.fillRect(0, 700, 1080, 1220);
      tag('t');
      c.fillStyle = '#fff';
      c.font = '800 90px ' + F;
      c.fillText('Fjord at dawn', 120, 1150);
    },
  },
  ghostnum: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#ffffff');
      tag('n');
      c.fillStyle = 'rgba(20,30,60,.12)';
      c.font = '900 520px ' + F;
      c.fillText('01', 130, 720);
      tag('h');
      c.fillStyle = '#14203c';
      c.font = '800 120px ' + F;
      c.fillText('Choose a site', 320, 560);
    },
  },
  price: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#fff8e7');
      tag('old');
      c.fillStyle = '#6b6b6b';
      c.font = '700 120px ' + F;
      c.fillText('$49', 400, 500);
      tag('cut');
      c.fillStyle = '#d00';
      c.fillRect(385, 455, 290 * ease((t - 0.5) / 0.4), 12);
      if (t > 1) {
        const s = back((t - 1) / 0.4);
        c.save();
        c.translate(1000, 500);
        c.scale(s, s);
        tag('new');
        c.fillStyle = '#0a7d32';
        c.font = '900 220px ' + F;
        c.fillText('$29', 0, 40);
        c.font = '600 60px ' + F;
        tag('per');
        c.fillText('/mo', 470, 40);
        c.restore();
      }
    },
  },
  superscript: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#0f172a');
      c.fillStyle = '#fff';
      let x = 300;
      const put = (s, px, dy, id) => {
        c.font = '700 ' + px + 'px ' + FS;
        tag(id);
        c.fillText(s, x, 560 + dy);
        x += c.measureText(s).width;
      };
      put('E = mc', 200, 0, 'a');
      put('2', 110, -90, 'b');
      x = 300;
      put('25', 200, 250, 'c');
      put('%', 100, 170, 'd');
      put(' off', 100, 250, 'e');
    },
  },
  dropcap: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#faf6ee');
      c.fillStyle = '#7a1f1f';
      c.font = '700 260px ' + FS;
      tag('cap');
      c.fillText('O', 200, 480);
      c.fillStyle = '#222';
      c.font = '400 64px ' + FS;
      tag('l1');
      c.fillText('nce the river froze,', 440, 350);
      tag('l2');
      c.fillText('the whole town came out', 440, 440);
      tag('l3');
      c.fillText('with lamps and sledges.', 210, 560);
    },
  },
  themeflip: {
    size: H,
    dur: 4,
    profile: 'wide',
    draw(c, t, tag, S) {
      const k = cl((t - 1.5) / 0.8);
      const m = (a, b) => Math.round(a + (b - a) * k);
      bg0(c, S, 'rgb(' + [m(255, 16), m(255, 18), m(255, 24)] + ')');
      tag('h');
      c.fillStyle = 'rgb(' + [m(17, 245), m(17, 245), m(17, 245)] + ')';
      c.font = '800 120px ' + F;
      c.fillText('Dark mode is here', 300, 560);
    },
  },
  zoom_through: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#1a2a6c');
      const z = t < 1.5 ? 1 : Math.pow(60, (t - 1.5) / 0.8);
      c.save();
      c.translate(960, 540);
      c.scale(z, z);
      c.globalAlpha = 1 - cl((t - 2) / 0.3);
      tag('z');
      c.fillStyle = '#fff';
      c.font = '900 160px ' + F;
      c.textAlign = 'center';
      c.fillText('BEGIN', 0, 55);
      c.restore();
    },
  },
  credits: {
    size: H,
    dur: 5,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#000');
      c.textAlign = 'center';
      c.fillStyle = '#fff';
      c.font = '500 50px ' + F;
      for (let i = 0; i < 14; i++) {
        tag('c' + i);
        c.fillText('Crew member number ' + (i + 1), 960, 1150 + i * 90 - t * 230);
      }
    },
  },
  vert_scroll_list: {
    size: V,
    dur: 4,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#eef2f7');
      tag('phone');
      c.fillStyle = '#fff';
      c.beginPath();
      c.roundRect(140, 300, 800, 860, 60);
      c.fill();
      const off = ease((t - 0.8) / 0.6) * 300 + ease((t - 2.4) / 0.6) * 300;
      c.save();
      c.beginPath();
      c.roundRect(140, 300, 800, 860, 60);
      c.clip();
      for (let i = 0; i < 14; i++) {
        const y = 420 + i * 150 - off;
        tag('r' + i);
        c.fillStyle = '#22303c';
        c.font = '600 46px ' + F;
        c.fillText('Message number ' + (i + 1), 220, y);
        tag('s' + i);
        c.fillStyle = '#5b6875';
        c.font = '400 32px ' + F;
        c.fillText('Tap to read more', 220, y + 50);
      }
      c.restore();
    },
  },
  text_swap: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#1b4332');
      c.font = '800 130px ' + F;
      c.fillStyle = '#fff';
      const p = ease((t - 1.3) / 0.5);
      tag('st');
      c.fillText('We build', 260, 560);
      c.save();
      c.beginPath();
      c.rect(960, 440, 900, 170);
      c.clip();
      if (p < 1) {
        tag('a');
        c.fillText('bridges', 970, 560 - 170 * p);
      }
      if (p > 0) {
        tag('b');
        c.fillText('trust', 970, 560 + 170 * (1 - p));
      }
      c.restore();
    },
  },
  speech_bubbles: {
    size: V,
    dur: 3,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#d8e8d0');
      const bub = (y, x, w, s, col, tc, t0, id) => {
        const p = back((t - t0) / 0.35);
        if (t < t0) return;
        c.save();
        c.translate(x, y + 120);
        c.scale(p, p);
        c.translate(-x, -y - 120);
        tag(id);
        c.fillStyle = col;
        c.beginPath();
        c.roundRect(x, y, w, 120, 50);
        c.fill();
        tag(id + 't');
        c.fillStyle = tc;
        c.font = '500 46px ' + F;
        c.fillText(s, x + 40, y + 77);
        c.restore();
      };
      bub(420, 110, 560, 'Are you there yet?', '#fff', '#111', 0.2, 'b1');
      bub(580, 430, 520, 'Five minutes away', '#0b5fff', '#fff', 1, 'b2');
      bub(740, 110, 430, 'Bring bread', '#fff', '#111', 1.7, 'b3');
    },
  },
  walker2d: {
    size: H,
    dur: 4,
    profile: 'wide',
    intent: { subjects: [{ of: 'op:head', frame: 'whole' }], contacts: [{ a: 'op:crate', on: 'op:table', from: 0, to: 2.5 }] },
    draw(c, t, tag, S) {
      bg0(c, S, '#bfe3f2');
      tag('ground');
      c.fillStyle = '#4b7b3f';
      c.fillRect(0, 850, 1920, 230);
      tag('table');
      c.fillStyle = '#7a5230';
      c.fillRect(1100, 650, 300, 24);
      c.fillRect(1120, 674, 20, 176);
      c.fillRect(1360, 674, 20, 176);
      const lift = ease((t - 2.6) / 0.8) * 200;
      tag('crate');
      c.fillStyle = '#c98b3e';
      c.fillRect(1180, 650 - 90 - lift, 120, 90);
      const x = 300 + Math.min(t, 2) * 380,
        ph = t < 2 ? t * 8 : 0;
      c.lineCap = 'round';
      c.lineWidth = 26;
      c.strokeStyle = '#2b2b55';
      tag('legs');
      for (const s of [1, -1]) {
        c.beginPath();
        c.moveTo(x, 650);
        c.lineTo(x + 70 * Math.sin(ph) * s, 745);
        c.lineTo(x + 60 * Math.sin(ph - 0.6) * s, 838);
        c.stroke();
      }
      tag('body');
      c.fillStyle = '#d1495b';
      c.beginPath();
      c.roundRect(x - 45, 440, 90, 220, 40);
      c.fill();
      tag('head');
      c.fillStyle = '#8d5a3b';
      c.beginPath();
      c.arc(x, 385, 52, 0, 7);
      c.fill();
      tag('arm');
      c.strokeStyle = '#8d5a3b';
      c.lineWidth = 22;
      c.beginPath();
      c.moveTo(x, 480);
      c.lineTo(t < 2.5 ? x + 40 : 1175, t < 2.5 ? 590 : 605 - lift);
      c.stroke();
    },
  },
  bounce2d: {
    size: H,
    dur: 3,
    profile: 'wide',
    intent: {
      contacts: [
        { a: 'op:ball', on: 'op:floor', from: 0, to: 0.4 },
        { a: 'op:ball', on: 'op:floor', from: 1.4, to: 1.7 },
      ],
    },
    draw(c, t, tag, S) {
      bg0(c, S, '#fdf0d5');
      tag('floor');
      c.fillStyle = '#003049';
      c.fillRect(0, 800, 1920, 280);
      let y = 800,
        sy = 1;
      if (t < 0.4) {
        sy = 1 - 0.25 * Math.sin((t / 0.4) * Math.PI);
      } else if (t < 1.4) {
        const u = t - 0.4;
        y = 800 - 1600 * u * (1 - u);
      } else if (t < 1.7) {
        sy = 1 - 0.3 * Math.sin(((t - 1.4) / 0.3) * Math.PI);
      }
      c.save();
      c.translate(960, y);
      c.scale(1 / sy, sy);
      tag('ball');
      c.fillStyle = '#d62828';
      c.beginPath();
      c.arc(0, -80, 80, 0, Math.PI * 2);
      c.fill();
      c.restore();
    },
  },
  quote_mark: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#f2efe9');
      tag('q');
      c.fillStyle = 'rgba(120,90,40,.25)';
      c.font = '900 400px ' + FS;
      c.fillText('“', 150, 520);
      tag('l');
      c.fillStyle = '#2a2a2a';
      c.font = '500 70px ' + FS;
      c.fillText('We only kept what', 260, 480);
      c.fillText('the tide gave back.', 260, 580);
    },
  },
  watermark: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#335c67');
      tag('wm');
      c.save();
      c.globalAlpha = 0.35;
      c.fillStyle = '#fff';
      c.font = '600 40px ' + F;
      c.fillText('small harbour films', 1360, 960);
      c.restore();
      tag('h');
      c.fillStyle = '#fff';
      c.font = '700 110px ' + F;
      c.fillText('Kiln day', 200, 300);
    },
  },
  clock_tight: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#222');
      c.fillStyle = '#fff';
      c.textAlign = 'center';
      c.font = '900 300px ' + F;
      tag('a');
      c.fillText('DAY', 960, 480);
      tag('b');
      c.fillText('ONE', 960, 720);
    },
  },
  tight_descenders: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#2b2118');
      c.fillStyle = '#fff';
      c.font = '900 200px ' + FS;
      tag('a');
      c.fillText('Stay hungry', 200, 460);
      tag('b');
      c.fillText('little falcon', 200, 620);
    },
  },
  gradient_text: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#0a0a14');
      const g = c.createLinearGradient(300, 0, 1500, 0);
      g.addColorStop(0, '#ff6b6b');
      g.addColorStop(1, '#feca57');
      tag('g');
      c.fillStyle = g;
      c.font = '900 180px ' + F;
      c.fillText('Afterglow', 300, 600);
    },
  },
  textbehind: {
    size: V,
    dur: 3,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#f6bd60');
      tag('big');
      c.fillStyle = '#5a1f00';
      c.font = '900 230px ' + F;
      c.textAlign = 'center';
      c.fillText('PEAK', 540, 700);
      tag('mount');
      c.fillStyle = '#2f3e46';
      c.beginPath();
      c.moveTo(100, 1920);
      c.lineTo(540, 610 + 10 * t);
      c.lineTo(980, 1920);
      c.fill();
    },
  },
  lyrics: {
    size: V,
    dur: 4,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#7a3b5e');
      c.font = '800 76px ' + F;
      const L = ['I left the light on', 'for the long road', 'down to the water', 'where you waited', 'all the winter'];
      const a = Math.floor(t / 1.0);
      L.forEach((s, i) => {
        c.globalAlpha = i === a ? 1 : 0.35;
        tag('l' + i);
        c.fillStyle = '#fff';
        c.fillText(s, 100, 460 + i * 150);
      });
      c.globalAlpha = 1;
    },
  },
  ui_disabled: {
    size: V,
    dur: 3,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#fff');
      tag('field');
      c.fillStyle = '#f2f2f7';
      c.fillRect(100, 500, 880, 130);
      tag('ph');
      c.font = '400 48px ' + F;
      const s = 'Hello Sam'.slice(0, Math.floor(cl((t - 1.2) / 1) * 9));
      c.fillStyle = s ? '#111' : '#8e8e93';
      c.fillText(s || 'Write a message', 140, 582);
      tag('btn');
      c.fillStyle = s ? '#007aff' : '#c7c7cc';
      c.fillRect(100, 700, 880, 130);
      tag('send');
      c.fillStyle = '#fff';
      c.font = '700 50px ' + F;
      c.textAlign = 'center';
      c.fillText('Send', 540, 783);
    },
  },
  outline_ghost: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#101418');
      tag('ghost');
      c.strokeStyle = '#59626b';
      c.lineWidth = 3;
      c.font = '900 300px ' + F;
      c.strokeText('WINTER', 250 - 20 * t, 640);
      tag('h');
      c.fillStyle = '#fff';
      c.font = '800 120px ' + F;
      c.fillText('Winter collection', 330, 590);
    },
  },
  car_drive: {
    size: H,
    dur: 3,
    profile: 'wide',
    intent: { subjects: [{ of: 'op:car' }], contacts: [{ a: 'op:wheel', on: 'op:road', from: 0, to: 3 }] },
    draw(c, t, tag, S) {
      bg0(c, S, '#cfe8f3');
      tag('road');
      c.fillStyle = '#444';
      c.fillRect(0, 800, 1920, 280);
      const x = 300 + 300 * t;
      tag('car');
      c.fillStyle = '#d1495b';
      c.fillRect(x, 650, 320, 100);
      tag('wheel');
      c.fillStyle = '#111';
      c.beginPath();
      c.arc(x + 70, 760, 40, 0, 7);
      c.fill();
    },
  },
  elevator: {
    size: H,
    dur: 3,
    profile: 'wide',
    intent: { contacts: [{ a: 'op:box', on: 'op:lift', from: 0, to: 3 }], inside: [{ a: 'op:lbl', b: 'op:box' }] },
    draw(c, t, tag, S) {
      bg0(c, S, '#22303c');
      const y = 850 - 400 * ease(t / 2.5),
        x = 600 + 80 * Math.sin(t * 2);
      tag('lift');
      c.fillStyle = '#889';
      c.fillRect(x - 200, y, 400, 30);
      tag('box');
      c.fillStyle = '#c98b3e';
      c.beginPath();
      c.roundRect(x - 90, y - 140, 180, 140, 16);
      c.fill();
      tag('lbl');
      c.fillStyle = '#111';
      c.font = '700 44px ' + F;
      c.fillText('Mugs', x - 65, y - 55);
    },
  },
  stack_cards: {
    size: V,
    dur: 3,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#1c2541');
      ['Pack light', 'Book early', 'Ask a local'].forEach((s, i) => {
        const p = ease((t - i * 0.8) / 0.6),
          y = 1500 * (1 - p) + 500 + i * 40;
        if (p <= 0) return;
        tag('c' + i);
        c.fillStyle = ['#ffd166', '#06d6a0', '#ef476f'][i];
        c.fillRect(140, y, 800, 420);
        tag('t' + i);
        c.fillStyle = '#10151f';
        c.font = '800 90px ' + F;
        c.fillText(s, 200, y + 230);
      });
    },
  },
  marker: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#fff');
      tag('m');
      c.fillStyle = '#ffe066';
      c.fillRect(530, 470, 520 * ease((t - 0.6) / 0.5), 100);
      tag('t');
      c.fillStyle = '#1a1a1a';
      c.font = '700 90px ' + FS;
      c.fillText('The quiet harbour', 200, 550);
    },
  },
  scramble: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#04110a');
      const s = 'ACCESS GRANTED',
        g = '#%&@$KXZ';
      const n = Math.floor((t / 1.2) * s.length);
      tag('s');
      c.fillStyle = '#4dff9a';
      c.font = '700 110px "Sample Mono", monospace';
      c.fillText([...s].map((ch, i) => (i < n || ch === ' ' ? ch : g[(i * 7 + Math.floor(t * 30) * 3) % g.length])).join(''), 300, 560);
    },
  },
  flipcard: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#2d3142');
      const a = ease((t - 1) / 0.8) * Math.PI,
        k = Math.cos(a);
      c.save();
      c.translate(960, 540);
      c.scale(Math.max(0.001, Math.abs(k)), 1);
      const f = k > 0;
      tag('card');
      c.fillStyle = f ? '#fff' : '#ef8354';
      c.fillRect(-350, -220, 700, 440);
      tag(f ? 'front' : 'back');
      c.fillStyle = '#14161f';
      c.textAlign = 'center';
      c.font = '800 100px ' + F;
      c.fillText(f ? 'Question' : 'Answer', 0, 35);
      c.restore();
    },
  },
  font_stack: {
    size: H,
    dur: 1,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#fff');
      c.fillStyle = '#111';
      [
        'system-ui, sans-serif',
        '-apple-system, "Segoe UI", sans-serif',
        'Georgia, serif',
        'ui-monospace, monospace',
        '"Helvetica Neue", Arial, sans-serif',
        'Impact, sans-serif',
      ].forEach((f, i) => {
        c.font = '700 60px ' + f;
        tag('f' + i);
        c.fillText('Family ' + i, 200, 200 + i * 110);
      });
    },
  },
  whippan: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      const p = cl((t - 1.4) / 0.25);
      const x = -1920 * (p * p * (3 - 2 * p));
      [
        ['#264653', 'Morning'],
        ['#6b2d1a', 'Midnight'],
      ].forEach(([col, s], i) => {
        tag('p' + i);
        c.fillStyle = col;
        c.fillRect(x + i * 1920, 0, 1920, 1080);
        tag('t' + i);
        c.fillStyle = '#fff';
        c.font = '900 180px ' + F;
        c.textAlign = 'center';
        c.fillText(s, x + i * 1920 + 960, 600);
      });
    },
  },
  subtitle_two: {
    size: H,
    dur: 4,
    profile: 'wide',
    draw(c, t, tag, S) {
      c.fillStyle = '#789';
      S.tag('v');
      c.drawImage(S.pic, 0, 0, 1920, 1080);
      const s = t < 2 ? ['Where did you leave', 'the blue canoe?'] : ['Under the bridge,', 'where it always is.'];
      c.font = '600 56px ' + F;
      c.textAlign = 'center';
      s.forEach((l, i) => {
        const w = c.measureText(l).width;
        tag('b' + i);
        c.fillStyle = 'rgba(0,0,0,.75)';
        c.fillRect(960 - w / 2 - 16, 850 + i * 72 - 56, w + 32, 72);
        tag('s' + i);
        c.fillStyle = '#fff';
        c.fillText(l, 960, 850 + i * 72);
      });
    },
  },
  year_counter: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#0b2027');
      tag('y');
      c.fillStyle = '#fff';
      c.font = '900 300px ' + F;
      c.textAlign = 'center';
      c.fillText(String(1950 + Math.floor(ease(t / 2.4) * 76)), 960, 640);
    },
  },
  eq_bars: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#111');
      for (let i = 0; i < 40; i++) {
        const h = 60 + 260 * Math.abs(Math.sin(t * 6 + i * 0.7) * Math.cos(t * 2.3 + i));
        tag('e' + i);
        c.fillStyle = '#4cc9f0';
        c.fillRect(200 + i * 38, 900 - h, 24, h);
      }
      tag('t');
      c.fillStyle = '#fff';
      c.font = '800 100px ' + F;
      c.fillText('Episode 12', 200, 300);
    },
  },
  path2d_card: {
    size: H,
    dur: 1,
    draw(c, t, tag, S) {
      bg0(c, S, '#101820');
      const p = new Path2D();
      p.roundRect(200, 300, 1300, 400, 40);
      tag('card');
      c.fillStyle = '#fff';
      c.fill(p);
      tag('t');
      c.fillStyle = '#111';
      c.font = '800 100px ' + F;
      c.fillText('Path2D card', 300, 540);
    },
  },
  putimage: {
    size: H,
    dur: 1,
    draw(c, t, tag, S) {
      bg0(c, S, '#101820');
      const im = new ImageData(1300, 400);
      im.data.fill(255);
      tag('noise');
      c.putImageData(im, 200, 300);
      tag('t');
      c.fillStyle = '#111';
      c.font = '800 100px ' + F;
      c.fillText('Pixels here', 300, 540);
    },
  },
  ghost_solid: {
    size: H,
    dur: 2,
    draw(c, t, tag, S) {
      bg0(c, S, '#ffffff');
      tag('n');
      c.fillStyle = '#e3e6ec';
      c.font = '900 520px ' + F;
      c.fillText('01', 130, 720);
      tag('h');
      c.fillStyle = '#14203c';
      c.font = '800 120px ' + F;
      c.fillText('Choose a site', 320, 560 + t);
    },
  },
  quote_solid: {
    size: H,
    dur: 2,
    draw(c, t, tag, S) {
      bg0(c, S, '#f2efe9');
      tag('q');
      c.fillStyle = '#d9cdb8';
      c.font = '900 400px ' + FS;
      c.fillText('“', 150, 520);
      tag('l');
      c.fillStyle = '#2a2a2a';
      c.font = '500 70px ' + FS;
      c.fillText('We only kept what', 260, 480);
      c.fillText('the tide gave back.', 260, 580 + t);
    },
  },
  circle_badge: {
    size: H,
    dur: 1,
    draw(c, t, tag, S) {
      bg0(c, S, '#101820');
      tag('disc');
      c.fillStyle = '#ffd400';
      c.beginPath();
      c.arc(960, 540, 260, 0, Math.PI * 2);
      c.fill();
      tag('t');
      c.fillStyle = '#111';
      c.textAlign = 'center';
      c.font = '900 160px ' + F;
      c.fillText('42', 960, 600);
    },
  },
  pill_button: {
    size: H,
    dur: 1,
    draw(c, t, tag, S) {
      bg0(c, S, '#fff');
      tag('b');
      c.fillStyle = '#0a58ca';
      c.beginPath();
      c.roundRect(700, 480, 520, 130, 65);
      c.fill();
      tag('t');
      c.fillStyle = '#fff';
      c.textAlign = 'center';
      c.font = '700 60px ' + F;
      c.fillText('Start free', 960, 567);
    },
  },
  // a text in the middle of a border: the border is only where its line is drawn
  bordered_quote: {
    size: H,
    dur: 2,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#f4efe6');
      tag('edge');
      c.strokeStyle = '#1c1c1c';
      c.lineWidth = 10;
      c.beginPath();
      c.roundRect(300, 260, 1320, 560, 40);
      c.stroke();
      c.font = '700 80px ' + FS;
      tag('quote');
      c.fillStyle = '#1c1c1c';
      c.fillText('Slow is smooth', 600, 560);
    },
  },
  // everything is dimmed but one button: the word on it stands in the hole
  spotlight_hole: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#ffffff');
      tag('button');
      c.fillStyle = '#0b5fff';
      c.fillRect(800, 480, 320, 120);
      c.font = '700 48px ' + F;
      tag('word');
      c.fillStyle = '#fff';
      c.fillText('Publish', 880, 556);
      const a = cl((t - 0.8) / 0.4) * 0.6;
      if (a > 0) {
        tag('dim');
        c.fillStyle = 'rgba(0,0,0,' + a + ')';
        c.beginPath();
        c.rect(0, 0, S.size[0], S.size[1]);
        c.rect(770, 450, 380, 180);
        c.fill('evenodd');
      }
    },
  },
  // letters turned round a word: their upright boxes tell nothing about where they are
  ring_letters: {
    size: V,
    dur: 2,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#1b1b2b');
      c.font = '800 72px ' + F;
      tag('middle');
      c.fillStyle = '#fff';
      c.textAlign = 'center';
      c.fillText('OPEN', 540, 990);
      c.font = '700 56px ' + F;
      [...'EVERY DAY UNTIL '].forEach((l, k) => {
        if (l === ' ') return;
        c.save();
        c.translate(540, 960);
        c.rotate((k / 16) * 2 * Math.PI + t * 0.4);
        tag('l' + k);
        c.fillStyle = '#ffd400';
        c.fillText(l, 0, -150);
        c.restore();
      });
    },
  },
};

/** The planted fault must be named, in its time. */
export const bad = {
  // a caption that cannot be read for two seconds, until the ground turns light
  b_late_dark: {
    size: H,
    dur: 5,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, t < 1.95 ? '#15181d' : '#f4efe6');
      c.font = '700 64px ' + F;
      tag('caption');
      c.fillStyle = '#1d2127';
      c.fillText('Read this caption now please', 500, 560);
    },
  },
  b_safe: {
    size: V,
    dur: 3,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#123');
      c.font = '800 80px ' + F;
      c.fillStyle = '#fff';
      tag('cap');
      c.fillText('Swipe for the map', 120, t < 1 ? 700 : 1650);
    },
  },
  b_safe_drift: {
    size: V,
    dur: 4,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#123');
      c.font = '800 80px ' + F;
      c.fillStyle = '#fff';
      tag('cap');
      c.fillText('Swipe for the map', 120, 1500 + 40 * t);
    },
  },
  b_safe_shake: {
    size: V,
    dur: 4,
    profile: 'vertical',
    draw(c, t, tag, S) {
      bg0(c, S, '#123');
      c.font = '800 80px ' + F;
      c.fillStyle = '#fff';
      tag('cap');
      c.fillText('Swipe for the map', 120 + 14 * Math.sin(t * 17), 1650 + 14 * Math.cos(t * 15));
    },
  },
  b_overlap: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#123');
      c.font = '800 100px ' + F;
      c.fillStyle = '#fff';
      tag('a');
      c.fillText('Leaves at nine', 300, 500);
      if (t >= 1.2 && t < 2.2) {
        tag('b');
        c.fillText('Platform four', 380, 540);
      }
    },
  },
  b_contrast: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#123');
      tag('card');
      c.fillStyle = t < 1.5 ? '#0a4a7a' : '#f0f0f0';
      c.fillRect(200, 350, 1300, 300);
      c.font = '800 100px ' + F;
      c.fillStyle = '#fff';
      tag('a');
      c.fillText('Leaves at nine', 300, 540);
    },
  },
  b_contrast_round: {
    size: H,
    dur: 3,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#123');
      tag('card');
      c.fillStyle = '#f0f0f0';
      c.beginPath();
      c.roundRect(200, 350, 1300, 300, 40);
      c.fill();
      c.font = '800 100px ' + F;
      c.fillStyle = '#fff';
      tag('a');
      c.fillText('Leaves at nine', 300, 540);
    },
  },
  b_contact: {
    size: H,
    dur: 3,
    profile: 'wide',
    intent: { contacts: [{ a: 'op:crate', on: 'op:table', from: 0, to: 3 }] },
    draw(c, t, tag, S) {
      bg0(c, S, '#cde');
      tag('table');
      c.fillStyle = '#753';
      c.fillRect(600, 700, 700, 40);
      tag('crate');
      c.fillStyle = '#c93';
      c.fillRect(800, 600 - (t >= 1.5 ? 12 : 0), 160, 100);
    },
  },
  b_frame: {
    size: H,
    dur: 3,
    profile: 'wide',
    intent: { subjects: [{ of: 'op:bird', frame: 'whole' }] },
    draw(c, t, tag, S) {
      bg0(c, S, '#cde');
      tag('bird');
      c.fillStyle = '#134';
      c.beginPath();
      c.ellipse(400 + 700 * t, 400, 80, 50, 0, 0, 7);
      c.fill();
    },
  },
  b_hidden: {
    size: H,
    dur: 3,
    profile: 'wide',
    intent: { subjects: [{ of: 'op:boat', min_visible: 0.5 }] },
    draw(c, t, tag, S) {
      bg0(c, S, '#cde');
      tag('boat');
      c.fillStyle = '#134';
      c.fillRect(800, 500, 240, 120);
      tag('cloud');
      c.fillStyle = '#fff';
      c.beginPath();
      c.ellipse(200 + 500 * t, 560, 260, 160, 0, 0, 7);
      c.fill();
    },
  },
  b_inside: {
    size: H,
    dur: 3,
    profile: 'wide',
    intent: { inside: [{ a: 'op:lbl', b: 'op:card' }] },
    draw(c, t, tag, S) {
      bg0(c, S, '#123');
      tag('card');
      c.fillStyle = '#fff';
      c.beginPath();
      c.roundRect(400, 400, 700, 200, 30);
      c.fill();
      tag('lbl');
      c.fillStyle = '#111';
      c.font = '700 80px ' + F;
      c.fillText(t < 1.4 ? 'Short' : 'A much longer label', 450, 530);
    },
  },
  b_apart: {
    size: H,
    dur: 3,
    profile: 'wide',
    intent: { apart: [{ a: 'op:car', b: 'op:wall' }] },
    draw(c, t, tag, S) {
      bg0(c, S, '#cde');
      tag('wall');
      c.fillStyle = '#753';
      c.fillRect(1200, 400, 100, 400);
      tag('car');
      c.fillStyle = '#c33';
      c.fillRect(300 + 375 * t, 650, 300, 150);
    },
  },
  b_font: {
    size: H,
    dur: 1,
    profile: 'wide',
    draw(c, t, tag, S) {
      bg0(c, S, '#123');
      c.fillStyle = '#fff';
      c.font = '700 100px "Brandon Text", sans-serif';
      tag('a');
      c.fillText('Leaves at nine', 300, 540);
    },
  },
  b_map_label: {
    size: H,
    dur: 4,
    profile: 'wide',
    draw(c, t, tag, S) {
      const z = 1 + 0.5 * ease(t / 4);
      c.save();
      c.translate(960, 540);
      c.scale(z, z);
      c.translate(-960, -540);
      c.fillStyle = '#a9d3e9';
      c.fillRect(0, 0, 1920, 1080);
      tag('land');
      c.fillStyle = '#efe6c9';
      c.beginPath();
      c.ellipse(960, 560, 760, 430, 0, 0, 7);
      c.fill();
      [
        ['Port Alma', 420, 560],
        ['Hillford', 900, 520],
        ['Easton', 1430, 600],
        ['Norwick', 900, 240],
      ].forEach(([s, x, y], i) => {
        tag('p' + i);
        c.fillStyle = '#b3261e';
        c.beginPath();
        c.arc(x, y, 9, 0, 7);
        c.fill();
        tag('n' + i);
        c.fillStyle = '#2b2b2b';
        c.font = '600 40px ' + F;
        c.fillText(s, x + 18, y + 13);
      });
      c.restore();
    },
  },
};

// A still white title, and something dark that comes in behind it. The title can be read from `until` seconds on.
// wait: how long nothing happens before that. page: white, where nobody sees the title, or a grey on which it is seen and
// cannot be read. cut: the scene changes 0.3 s later, before anyone has read it.
const BEHIND = {
  panel: (c, k) => c.rect(100, 430, Math.min(1200 * k, 1300), 200),
  wipe: (c, k) => c.rect(0, 0, Math.min(1300 * k, 1920), 1080),
  circle: (c, k) => c.arc(100, 520, Math.min(1200 * k, 2200), 0, Math.PI * 2),
};
const title = (c, tag) => {
  c.font = '800 120px ' + F;
  tag('title');
  c.fillStyle = '#ffffff';
  c.fillText('Night shift', 600, 560);
};
const reveal = (how, until, { cut = false, wait = 0, page = '#ffffff' } = {}) => ({
  size: H,
  dur: wait + until + 1.5,
  profile: 'wide',
  draw(c, t, tag, S) {
    if (cut && t > wait + until + 0.25) {
      bg0(c, S, '#203040');
      return;
    }
    bg0(c, S, page);
    if (t > wait) {
      tag('dark');
      c.fillStyle = '#15181d';
      c.beginPath();
      BEHIND[how](c, (t - wait) / until);
      c.fill();
    }
    title(c, tag);
  },
});
const PALE = '#eeeeee';
for (const how of Object.keys(BEHIND)) {
  for (const until of [0.5, 0.8, 1, 1.3]) {
    const n = `${how}_${until.toFixed(1).replace('.', '')}`;
    good['reveal_' + n] = reveal(how, until);
    bad[`b_reveal_${n}_cut`] = reveal(how, until, { cut: true });
    if (until <= 1) good['pale_' + n] = reveal(how, until, { page: PALE });
    else bad['b_pale_' + n] = reveal(how, until, { page: PALE });
  }
}
good.reveal_after_3s = reveal('panel', 0.5, { wait: 3 });
// the page changes from one frame to the next: dark(t) says when it is dark
const switched = (dur, page, dark, last = dur) => ({
  size: H,
  dur,
  profile: 'wide',
  draw(c, t, tag, S) {
    bg0(c, S, dark(t) ? '#15181d' : page);
    if (t < last - 0.01) title(c, tag);
  },
});
good.jump_in = switched(3, '#ffffff', (t) => t > 1.45);
bad.b_pale_jump_in = switched(3, PALE, (t) => t > 1.45);
// the panel is there at once and then drifts, or it is drawn on every second frame only
const drawn = (page, box) => ({
  size: H,
  dur: 3,
  profile: 'wide',
  draw(c, t, tag, S) {
    bg0(c, S, page);
    const b = box(t);
    if (b) {
      tag('dark');
      c.fillStyle = '#15181d';
      c.fillRect(...b);
    }
    title(c, tag);
  },
});
// a wipe over the whole page crosses a short word between two frames: that is a move, and no jump
good.fast_wipe_short_word = {
  ...drawn('#ffffff', () => null),
  draw(c, t, tag, S) {
    bg0(c, S, '#ffffff');
    if (t > 1) {
      tag('dark');
      c.fillStyle = '#15181d';
      c.fillRect(0, 400, 1920 * Math.min(1, (t - 1) / 0.5), 280);
    }
    c.font = '700 48px ' + F;
    tag('word');
    c.fillStyle = '#ffffff';
    c.fillText('Go', 900, 560);
  },
};
good.jump_in_drifts = drawn('#ffffff', (t) => t > 1.45 && [120 - 10 * t, 430, 1300, 200]);
bad.b_pale_jump_in_drifts = drawn(PALE, (t) => t > 0.65 && [120 - 10 * t, 430, 1300, 200]);
good.pale_on_twos = drawn(PALE, (t) => t > 0.15 && [100, 430, 1300 * Math.min(1, Math.floor(t * 5 + 0.01) / 5 / 0.8), 200]);
good.jump_out = switched(3, '#ffffff', (t) => t < 1.45);
bad.b_pale_jump_out = switched(3, PALE, (t) => t < 1.45, 2.4);
// the dark page fades away in 0.4 s, and the pale title stays for a while
const faded = (last) => ({
  size: H,
  dur: 3,
  profile: 'wide',
  draw(c, t, tag, S) {
    bg0(c, S, PALE);
    c.globalAlpha = Math.max(0, Math.min(1, (1.6 - t) / 0.4));
    if (c.globalAlpha > 0) bg0(c, S, '#15181d');
    c.globalAlpha = 1;
    if (t < last - 0.01) title(c, tag);
  },
});
good.pale_out_08 = faded(2.2);
bad.b_pale_out_13 = faded(2.7);
// seen for 0.8 s, not seen for 0.5 s, and seen for 0.7 s until the panel is there: each stretch counts by itself
good.pale_twice = {
  ...reveal('panel', 0.5),
  dur: 3.5,
  draw(c, t, tag, S) {
    bg0(c, S, t > 0.75 && t < 1.25 ? '#ffffff' : PALE);
    if (t > 1.5) {
      tag('dark');
      c.fillStyle = '#15181d';
      c.beginPath();
      BEHIND.panel(c, (t - 1.5) / 0.5);
      c.fill();
    }
    title(c, tag);
  },
};
// eleven letters take 0.55 s to read
good.out_read_06 = switched(3, '#ffffff', (t) => t < 0.55);
bad.b_out_read_05 = switched(3, '#ffffff', (t) => t < 0.45);
// 1.04:1, which nobody sees, and 1.11:1, which is seen on a big title
good.reveal_page_250 = reveal('panel', 0.5, { wait: 2, page: '#fafafa' });
bad.b_reveal_page_242 = reveal('panel', 0.5, { wait: 2, page: '#f2f2f2' });
