# Marauder's Map（活点地图）

与魔法日记共用 `riddle-web` 入口。打开首页后选择「活点地图」。

在空白羊皮纸上写下口令，地图苏醒；写上封印语，再变回白纸。地图选区与轨迹下一步接入高德。

> 非官方同人小作品，仅供学习与娱乐。

## 启动

```bash
cargo build --release --bin riddle-web
RIDDLE_MOCK=1 MARAUDER_MOCK=1 ./target/release/riddle-web
# 打开 http://127.0.0.1:9314 → 活点地图
```

正式使用时去掉 Mock，在地图设置页填写：

1. **Kimi API Key**（识别手写口令）
2. **高德 JS API Key**（Web 端）
3. **高德安全密钥** `securityJsCode`

配置写入：

```text
$HOME/.config/marauder/oracle.env
```

## 口令

- 启动：`I solemnly swear that I am up to no good` / `我庄严发誓我不干好事`
- 封印：`Mischief managed` / `恶作剧完成`

## 高德准备

1. [高德开放平台](https://lbs.amap.com/) 账号  
2. 应用里添加 **Web端(JS API)** Key  
3. 配对 **安全密钥**  
4. 本机 `127.0.0.1` 一般可直接测；公网需配白名单  

选区将用 `AMap.DistrictSearch`（下一步）。密钥也可手动写进 `marauder.env`（勿提交仓库）。

## 页面

- 选择页：`/`
- 地图：`/map/`
- 日记：`/diary/`
- 左上角 ⌂ 返回选择；右上角 ◇ 全屏 / 长按重配密钥
