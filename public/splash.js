(function () {
  var canvas = document.getElementById("splash-canvas");
  if (!canvas) return;
  var ctx = canvas.getContext("2d");
  var width = (canvas.width = window.innerWidth);
  var height = (canvas.height = window.innerHeight);

  window.addEventListener("resize", function () {
    width = canvas.width = window.innerWidth;
    height = canvas.height = window.innerHeight;
  });

  var BUILTIN_SPRITES = { pumpkin: "/images/decor/pumpkin.png" };
  var GRAVITY = 0.05;

  function spriteUrl(name) {
    if (typeof name !== "string") return BUILTIN_SPRITES.pumpkin;
    if (BUILTIN_SPRITES[name]) return BUILTIN_SPRITES[name];
    if (name.indexOf("https://") === 0) return name;
    return BUILTIN_SPRITES.pumpkin;
  }

  function readDecor() {
    try {
      var ipc = window.__TAURI_INTERNALS__;
      if (!ipc || typeof ipc.invoke !== "function") return Promise.resolve(null);
      return ipc.invoke("get_live").then(
        function (live) {
          return live && live.decor && typeof live.decor === "object" ? live.decor.splash : null;
        },
        function () {
          return null;
        }
      );
    } catch (e) {
      return Promise.resolve(null);
    }
  }

  function start(settings) {
    if (!settings || settings.enabled !== true) return;

    var count = Number(settings && settings.count);
    if (!isFinite(count) || count <= 0) count = 26;
    count = Math.min(80, Math.round(count));

    var texture = new Image();
    texture.src = spriteUrl(settings && settings.sprite);

    function spawn(seeded) {
      var vx0 = (Math.random() - 0.5) * 3.4;
      var vMax = Math.sqrt(2 * GRAVITY * height * 0.92);
      var vy0 = -vMax * (0.55 + Math.random() * 0.45);
      var flight = (2 * -vy0) / GRAVITY;
      var age = seeded ? Math.random() * flight : 0;
      return {
        x: width * (0.1 + Math.random() * 0.8) + vx0 * age,
        y: height + 30 + vy0 * age + 0.5 * GRAVITY * age * age,
        size: 24 + Math.random() * 20,
        vx: vx0,
        vy: vy0 + GRAVITY * age,
        rotation: (Math.random() - 0.5) * 0.8,
        vRot: (Math.random() - 0.5) * 0.04,
        alpha: 0.5 + Math.random() * 0.45,
      };
    }

    var items = [];
    for (var i = 0; i < count; i++) items.push(spawn(true));

    function frame() {
      if (!document.getElementById("splash-canvas")) return;
      ctx.clearRect(0, 0, width, height);
      var ready = texture.complete && texture.naturalWidth > 0;
      for (var j = 0; j < items.length; j++) {
        var p = items[j];
        p.vy += GRAVITY;
        p.x += p.vx;
        p.y += p.vy;
        p.rotation += p.vRot;
        if ((p.vy > 0 && p.y - p.size > height) || p.x < -120 || p.x > width + 120) {
          items[j] = spawn(false);
          continue;
        }
        if (!ready) continue;
        ctx.save();
        ctx.translate(p.x, p.y);
        ctx.rotate(p.rotation);
        ctx.globalAlpha = p.alpha;
        ctx.imageSmoothingEnabled = false;
        ctx.drawImage(texture, -p.size / 2, -p.size / 2, p.size, p.size);
        ctx.restore();
      }
      requestAnimationFrame(frame);
    }
    frame();
  }

  var started = false;
  function once(settings) {
    if (started) return;
    started = true;
    start(settings);
  }
  readDecor().then(once, function () {
    once(null);
  });
  setTimeout(function () {
    once(null);
  }, 400);
})();
