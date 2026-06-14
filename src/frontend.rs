pub const PAGE: &str = r##"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>SD Image Generator</title>
<style>
* { box-sizing: border-box; margin: 0; padding: 0; }
body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: #0f0f0f; color: #e0e0e0; min-height: 100vh; display: flex; flex-direction: column; }
.header { background: #1a1a1a; border-bottom: 1px solid #333; padding: 12px 20px; display: flex; align-items: center; justify-content: space-between; }
.header h1 { font-size: 1.2rem; color: #fff; }
.header .new-chat { padding: 6px 14px; border: 1px solid #555; border-radius: 6px; background: transparent; color: #ccc; cursor: pointer; font-size: 0.85rem; }
.header .new-chat:hover { background: #2a2a2a; border-color: #888; }
#chat { flex: 1; overflow-y: auto; padding: 20px; max-width: 900px; margin: 0 auto; width: 100%; }
.message { margin-bottom: 24px; }
.message.user { text-align: right; }
.message.user .bubble { background: #2a1f5e; border-radius: 12px 12px 4px 12px; padding: 10px 14px; display: inline-block; max-width: 75%; text-align: left; color: #e0e0e0; word-break: break-word; }
.message.assistant { text-align: left; }
.message.assistant .bubble { background: #1a1a1a; border: 1px solid #333; border-radius: 12px 12px 12px 4px; padding: 10px 14px; display: inline-block; max-width: 85%; }
.message.assistant img { max-width: 100%; max-height: 500px; border-radius: 8px; cursor: pointer; }
.message.assistant .meta { font-size: 0.75rem; color: #666; margin-top: 6px; }
.message.assistant .actions { margin-top: 6px; }
.message.assistant .actions button { padding: 4px 10px; border: 1px solid #444; border-radius: 4px; background: transparent; color: #888; cursor: pointer; font-size: 0.8rem; margin-right: 6px; }
.message.assistant .actions button:hover { background: #2a2a2a; color: #ccc; }
.message.system { text-align: center; }
.message.system .bubble { background: transparent; color: #555; font-size: 0.85rem; padding: 20px; }
#input-area { background: #1a1a1a; border-top: 1px solid #333; padding: 16px 20px; }
#input-area .container { max-width: 900px; margin: 0 auto; display: flex; gap: 10px; align-items: flex-end; }
#prompt-input { flex: 1; padding: 10px 14px; border: 1px solid #333; border-radius: 8px; background: #0f0f0f; color: #e0e0e0; font-size: 0.95rem; resize: none; min-height: 44px; max-height: 120px; font-family: inherit; }
#prompt-input:focus { outline: none; border-color: #6c5ce7; }
#send-btn { padding: 10px 20px; border: none; border-radius: 8px; background: #6c5ce7; color: #fff; font-size: 0.95rem; cursor: pointer; white-space: nowrap; }
#send-btn:hover { background: #5a4bd1; }
#send-btn:disabled { background: #444; cursor: not-allowed; }
#settings-row { max-width: 900px; margin: 0 auto; display: flex; gap: 16px; padding: 8px 0 0 0; align-items: center; }
#settings-row label { font-size: 0.8rem; color: #666; }
#settings-row input[type="range"] { width: 100px; accent-color: #6c5ce7; }
#settings-row select { padding: 4px 8px; border: 1px solid #333; border-radius: 4px; background: #0f0f0f; color: #ccc; font-size: 0.8rem; }
#denoise-value, #step-value { color: #888; font-size: 0.8rem; min-width: 32px; display: inline-block; }
.spinner { display: inline-block; text-align: center; padding: 24px 0; }
.spinner-icon { display: inline-block; width: 24px; height: 24px; border: 2px solid #333; border-top-color: #6c5ce7; border-radius: 50%; animation: spin 0.8s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
.error-msg { color: #ff6b6b; background: #3d1111; border: 1px solid #6b2020; border-radius: 8px; padding: 10px 14px; display: inline-block; max-width: 75%; }
.lightbox { display: none; position: fixed; top: 0; left: 0; width: 100%; height: 100%; background: rgba(0,0,0,0.9); z-index: 1000; align-items: center; justify-content: center; }
.lightbox img { max-width: 95vw; max-height: 95vh; }
.lightbox.show { display: flex; }
</style>
</head>
<body>
<div class="header">
  <h1>Stable Diffusion Chat</h1>
  <button class="new-chat" onclick="newConversation()">+ 新对话</button>
</div>
<div id="chat">
  <div class="message system"><div class="bubble">输入提示词开始生成。后续每次输入都会在上次结果基础上修改。</div></div>
</div>
<div id="lightbox" class="lightbox" onclick="this.classList.remove('show')"><img id="lightbox-img" alt=""></div>
<div id="input-area">
  <div class="container">
    <textarea id="prompt-input" rows="1" placeholder="描述你想要的效果..." onkeydown="if(event.key==='Enter'&&!event.shiftKey){event.preventDefault();send();}"></textarea>
    <button id="send-btn" onclick="send()">生成</button>
  </div>
  <div id="settings-row">
    <label>步数 <span id="step-value">20</span></label>
    <input type="range" id="steps" min="1" max="50" value="20" oninput="document.getElementById('step-value').textContent=this.value">
    <label>重绘 <span id="denoise-value">0.70</span></label>
    <input type="range" id="denoise" min="0.1" max="1.0" step="0.05" value="0.70" oninput="document.getElementById('denoise-value').textContent=parseFloat(this.value).toFixed(2)">
    <label>尺寸</label>
    <select id="size">
      <option value="512x512">512²</option>
      <option value="768x768" selected>768²</option>
      <option value="1024x1024">1024²</option>
      <option value="512x768">竖版</option>
      <option value="768x512">横版</option>
    </select>
  </div>
</div>
<script>
var lastImageUrl = null;
var lastImageB64 = null;
var isFirstMessage = true;

function newConversation() {
  lastImageUrl = null;
  lastImageB64 = null;
  isFirstMessage = true;
  document.getElementById('chat').innerHTML =
    '<div class="message system"><div class="bubble">新对话。输入提示词开始生成。</div></div>';
}

async function loadImageAsBase64(url) {
  var resp = await fetch(url);
  var blob = await resp.blob();
  return new Promise(function(resolve) {
    var reader = new FileReader();
    reader.onload = function() { resolve(reader.result); };
    reader.readAsDataURL(blob);
  });
}

function addMessage(type, content) {
  var chat = document.getElementById('chat');
  var div = document.createElement('div');
  div.className = 'message ' + type;
  if (type === 'user') {
    div.innerHTML = '<div class="bubble">' + escapeHtml(content) + '</div>';
  } else if (type === 'assistant') {
    div.innerHTML = '<div class="bubble">' + content + '</div>';
  } else if (type === 'loading') {
    div.innerHTML = '<div class="spinner"><div class="spinner-icon"></div></div>';
  } else if (type === 'error') {
    div.innerHTML = '<div class="error-msg">' + escapeHtml(content) + '</div>';
  }
  chat.appendChild(div);
  chat.scrollTop = chat.scrollHeight;
  return div;
}

function escapeHtml(text) {
  var d = document.createElement('div');
  d.textContent = text;
  return d.innerHTML;
}

async function send() {
  var input = document.getElementById('prompt-input');
  var prompt = input.value.trim();
  if (!prompt) return;

  var btn = document.getElementById('send-btn');
  btn.disabled = true;
  input.value = '';

  addMessage('user', prompt);
  var loadingDiv = addMessage('loading');

  var sizeVal = document.getElementById('size').value;
  var w_h = sizeVal.split('x').map(Number);
  var steps = parseInt(document.getElementById('steps').value);

  var body = {
    prompt: prompt,
    steps: steps,
    width: w_h[0],
    height: w_h[1],
    negative_prompt: 'ugly, blurry, low quality, distorted, bad anatomy'
  };

  if (lastImageB64) {
    body.init_image = lastImageB64;
    body.denoise = parseFloat(document.getElementById('denoise').value);
  }

  try {
    var resp = await fetch('/api/generate', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify(body)
    });
    var data = await resp.json();
    if (!resp.ok) throw new Error(data.error || 'Unknown error');

    var imgUrl = '/api/image?name=' + encodeURIComponent(data.filename);

    // Remove loading, add result
    loadingDiv.remove();

    var metaText = steps + ' steps';
    if (lastImageB64) {
      metaText += ' | denoise ' + parseFloat(document.getElementById('denoise')).value.toFixed(2);
    }
    metaText += ' | ' + w_h[0] + 'x' + w_h[1];

    var content = '<img src="' + imgUrl + '" alt="" onclick="openLightbox(this.src)">' +
      '<div class="meta">' + metaText + '</div>' +
      '<div class="actions">' +
        '<button onclick="retryFromThis(\'' + data.filename + '\')">从此重试</button>' +
        '<button onclick="downloadImage(\'' + data.filename + '\')">下载</button>' +
      '</div>';
    addMessage('assistant', content);

    // Store for next turn
    lastImageUrl = imgUrl;
    lastImageB64 = await loadImageAsBase64(imgUrl);
    isFirstMessage = false;

  } catch (e) {
    loadingDiv.remove();
    addMessage('error', 'Error: ' + e.message);
  } finally {
    btn.disabled = false;
    input.focus();
  }
}

function retryFromThis(filename) {
  var imgUrl = '/api/image?name=' + encodeURIComponent(filename);
  lastImageUrl = imgUrl;
  loadImageAsBase64(imgUrl).then(function(b64) {
    lastImageB64 = b64;
    isFirstMessage = false;
    document.getElementById('chat').appendChild(
      (function() {
        var div = document.createElement('div');
        div.className = 'message system';
        div.innerHTML = '<div class="bubble">已设为当前起点，输入新提示词继续修改</div>';
        return div;
      })()
    );
  });
}

function downloadImage(filename) {
  var a = document.createElement('a');
  a.href = '/api/image?name=' + encodeURIComponent(filename);
  a.download = filename;
  a.click();
}

function openLightbox(src) {
  document.getElementById('lightbox-img').src = src;
  document.getElementById('lightbox').classList.add('show');
}
</script>
</body>
</html>
"##;
