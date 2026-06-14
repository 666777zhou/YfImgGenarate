pub const PAGE: &str = r##"<!DOCTYPE html>
<html lang="zh-CN">
<head>
<meta charset="UTF-8">
<meta name="viewport" content="width=device-width, initial-scale=1.0">
<title>SD Image Generator</title>
<style>
* { box-sizing: border-box; margin: 0; padding: 0; }
body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; background: #0f0f0f; color: #e0e0e0; min-height: 100vh; }
.container { max-width: 800px; margin: 0 auto; padding: 20px; }
h1 { text-align: center; margin-bottom: 24px; font-size: 1.8rem; color: #fff; }
.form-group { margin-bottom: 16px; }
label { display: block; margin-bottom: 6px; font-size: 0.9rem; color: #aaa; }
textarea, input[type="text"], select { width: 100%; padding: 10px 12px; border: 1px solid #333; border-radius: 8px; background: #1a1a1a; color: #e0e0e0; font-size: 0.95rem; resize: vertical; }
textarea:focus, input:focus, select:focus { outline: none; border-color: #6c5ce7; }
.row { display: flex; gap: 12px; }
.row > div { flex: 1; }
input[type="range"] { width: 100%; accent-color: #6c5ce7; }
.btn { width: 100%; padding: 12px; border: none; border-radius: 8px; background: #6c5ce7; color: #fff; font-size: 1rem; cursor: pointer; transition: background 0.2s; }
.btn:hover { background: #5a4bd1; }
.btn:disabled { background: #444; cursor: not-allowed; }
#spinner { display: none; text-align: center; margin: 16px 0; }
.spinner-icon { display: inline-block; width: 32px; height: 32px; border: 3px solid #333; border-top-color: #6c5ce7; border-radius: 50%; animation: spin 0.8s linear infinite; }
@keyframes spin { to { transform: rotate(360deg); } }
#result { margin-top: 24px; text-align: center; }
#result img { max-width: 100%; border-radius: 8px; border: 1px solid #333; }
#error { display: none; margin-top: 16px; padding: 12px; background: #3d1111; border: 1px solid #6b2020; border-radius: 8px; color: #ff6b6b; }
#history { margin-top: 32px; }
#history h2 { font-size: 1.1rem; margin-bottom: 12px; color: #aaa; }
#history .thumbnails { display: flex; gap: 8px; flex-wrap: wrap; }
#history img { width: 120px; height: 120px; object-fit: cover; border-radius: 6px; cursor: pointer; border: 2px solid transparent; transition: border-color 0.2s; }
#history img:hover { border-color: #6c5ce7; }
#step-value, #size-value { color: #aaa; font-size: 0.85rem; margin-left: 4px; }
</style>
</head>
<body>
<div class="container">
<h1>Stable Diffusion</h1>
<div class="form-group">
  <label>正向提示词</label>
  <textarea id="prompt" rows="3" placeholder="A beautiful landscape, mountain lake at sunset, high quality, detailed"></textarea>
</div>
<div class="form-group">
  <label>反向提示词</label>
  <input type="text" id="negative" placeholder="ugly, blurry, low quality, distorted" value="ugly, blurry, low quality, distorted">
</div>
<div class="row">
  <div class="form-group">
    <label>步数 <span id="step-value">20</span></label>
    <input type="range" id="steps" min="1" max="50" value="20" oninput="document.getElementById('step-value').textContent=this.value">
  </div>
  <div class="form-group">
    <label>尺寸</label>
    <select id="size">
      <option value="512x512">512 x 512</option>
      <option value="768x768" selected>768 x 768</option>
      <option value="1024x1024">1024 x 1024</option>
      <option value="512x768">512 x 768 (竖版)</option>
      <option value="768x512">768 x 512 (横版)</option>
    </select>
  </div>
</div>
<button class="btn" id="generate" onclick="generate()">生成图片</button>
<div id="spinner"><div class="spinner-icon"></div><p style="margin-top:8px;color:#aaa">生成中...</p></div>
<div id="error"></div>
<div id="result"></div>
<div id="history"><h2>历史记录</h2><div class="thumbnails"></div></div>
</div>
<script>
async function generate() {
  const btn = document.getElementById('generate');
  const spinner = document.getElementById('spinner');
  const errorDiv = document.getElementById('error');
  const resultDiv = document.getElementById('result');
  const sizeVal = document.getElementById('size').value;
  const [width, height] = sizeVal.split('x').map(Number);

  btn.disabled = true;
  spinner.style.display = 'block';
  errorDiv.style.display = 'none';
  resultDiv.innerHTML = '';

  try {
    const resp = await fetch('/api/generate', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({
        prompt: document.getElementById('prompt').value,
        negative_prompt: document.getElementById('negative').value,
        steps: parseInt(document.getElementById('steps').value),
        width: width,
        height: height
      })
    });
    const data = await resp.json();
    if (!resp.ok) throw new Error(data.error || 'Unknown error');
    const imgUrl = '/api/image?name=' + encodeURIComponent(data.filename);
    resultDiv.innerHTML = '<img src="' + imgUrl + '" alt="Generated image">';
    addToHistory(imgUrl);
  } catch (e) {
    errorDiv.textContent = 'Error: ' + e.message;
    errorDiv.style.display = 'block';
  } finally {
    btn.disabled = false;
    spinner.style.display = 'none';
  }
}

var historyImages = [];
function addToHistory(url) {
  historyImages.unshift(url);
  if (historyImages.length > 20) historyImages.pop();
  var container = document.querySelector('#history .thumbnails');
  container.innerHTML = '';
  historyImages.forEach(function(u) {
    var img = document.createElement('img');
    img.src = u;
    img.onclick = function() {
      document.getElementById('result').innerHTML = '<img src="' + u + '" alt="Generated image">';
    };
    container.appendChild(img);
  });
}
</script>
</body>
</html>
"##;
