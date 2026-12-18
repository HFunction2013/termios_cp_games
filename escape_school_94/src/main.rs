//! 逃离学校 9.4 —— 原 C++（Windows 版）的 Rust 跨平台移植
//!
//! 对应 `original_cpp/逃离学校9.4_原版.cpp`（作者 zengkeman）。
//! 原版依赖 windows.h（GetAsyncKeyState / SetConsoleTextAttribute /
//! SetConsoleTitle / Sleep / MessageBoxW / system("cls")），本移植改为：
//! - 实时按键：crossterm 原始模式 + 事件轮询（替代 GetAsyncKeyState）
//! - 颜色/清屏/光标/窗口标题：ANSI 转义序列
//! - 延时：std::thread::sleep
//! - 存档失败提示：直接输出“无法存档”，替代 MessageBoxW
//!
//! 玩法与原版 9.4 对齐：6 张地图、难度系统（简单/正常/困难）、
//! NPC 追逐、体力与速度系统、Q 存档、主菜单回档、彩蛋（@zkm / pl）、
//! 通关后生成“你的游戏过程.cpp”（跨平台 ANSI 版回放）。

use gamekit::{FrameKeys, KeyCode, RawMode};
use std::io::Write;

// ---------------------------------------------------------------------------
// 基础类型
// ---------------------------------------------------------------------------

type Map = Vec<Vec<String>>;

fn make_map(h: usize, w: usize) -> Map {
    vec![vec!["  ".to_string(); w]; h]
}

#[inline]
fn set(map: &mut Map, x: usize, y: usize, v: &str) {
    map[x][y] = v.to_string();
}

fn map_cell(map: &Map, x: i32, y: i32) -> &str {
    if x < 0 || y < 0 || x as usize >= map.len() || y as usize >= map[0].len() {
        return "墙";
    }
    map[x as usize][y as usize].as_str()
}

fn set_map_cell(map: &mut Map, x: i32, y: i32, v: &str) {
    if x >= 0 && y >= 0 && (x as usize) < map.len() && (y as usize) < map[0].len() {
        map[x as usize][y as usize] = v.to_string();
    }
}

fn map_of(world: &mut World, id: i32) -> &mut Map {
    match id {
        1 => &mut world.a1,
        2 => &mut world.a2,
        3 => &mut world.a3,
        4 => &mut world.a4,
        5 => &mut world.a5,
        _ => &mut world.a6,
    }
}

#[derive(Clone)]
struct Npc {
    x: i32,
    y: i32,
    s: String,
}

fn npc(x: i32, y: i32, s: &str) -> Npc {
    Npc {
        x,
        y,
        s: s.to_string(),
    }
}

#[derive(Clone)]
struct Save {
    name: String,
    map1: i32,
    map2: i32,
    x: i32,
    y: i32,
    a: String,
    lv: i32,
    a1: Map,
    a2: Map,
    a3: Map,
    a4: Map,
    a5: Map,
    a6: Map,
    wd: String,
    #[allow(dead_code)]
    a1npc: Vec<Npc>,
    a2npc: Vec<Npc>,
    #[allow(dead_code)]
    a3npc: Vec<Npc>,
    a4npc: Vec<Npc>,
    a5npc: Vec<Npc>,
    a6npc: Vec<Npc>,
    li: f64,
    bli: f64,
    start_end: Vec<String>,
}

struct Core {
    way: i32,
    li: f64,
    bli: f64,
    lv: i32,
    map1: i32,
    map2: i32,
    map3: i32,
    wd: String,
    cd: Vec<Save>,
    cd_o: bool,
    cd_x: i32,
    cd_y: i32,
    cd_a: String,
    zkm: i32,
    pl: i32,
    start_end: Vec<String>,
}

struct World {
    a1: Map,
    a2: Map,
    a3: Map,
    a4: Map,
    a5: Map,
    a6: Map,
    #[allow(dead_code)]
    a1npc: Vec<Npc>,
    a2npc: Vec<Npc>,
    #[allow(dead_code)]
    a3npc: Vec<Npc>,
    a4npc: Vec<Npc>,
    a5npc: Vec<Npc>,
    a6npc: Vec<Npc>,
}

#[inline]
fn col(n: u8) -> &'static str {
    gamekit::color::win_color(n)
}

fn emit(s: &str) {
    print!("{}", s);
    let _ = std::io::stdout().flush();
}

fn emitln(s: &str) {
    print!("{}\r\n", s);
    let _ = std::io::stdout().flush();
}

// ---------------------------------------------------------------------------
// 地图初始化（等价于原版 ready()）
// ---------------------------------------------------------------------------

fn ready(world: &mut World, core: &mut Core) {
    core.bli = 1.0;
    core.map2 = 1;
    core.map1 = 1;
    core.li = 1.0;
    core.wd = " ".to_string();

    // 回放：帧列表在原版中带有 windows.h 头；Rust 版使用跨平台 ANSI 回放
    core.start_end.clear();

    world.a1npc.clear();
    world.a2npc.clear();
    world.a3npc.clear();
    world.a4npc.clear();
    world.a5npc.clear();
    world.a6npc.clear();

    // ---------- 地图 a1：宿舍 8x8 ----------
    world.a1 = make_map(8, 8);
    for c in 1..=7 {
        set(&mut world.a1, 1, c, "墙");
        set(&mut world.a1, 7, c, "墙");
    }
    for r in 2..=5 {
        set(&mut world.a1, r, 1, "墙");
        set(&mut world.a1, r, 7, "墙");
        set(&mut world.a1, r, 2, "床");
        set(&mut world.a1, r, 6, "床");
    }
    set(&mut world.a1, 6, 1, "墙");
    set(&mut world.a1, 6, 7, "墙");
    set(&mut world.a1, 6, 2, "柜");
    set(&mut world.a1, 6, 6, "柜");
    set(&mut world.a1, 7, 4, "门");

    // ---------- 地图 a2：宿舍楼走廊 19x13 ----------
    world.a2 = make_map(19, 13);
    for c in 3..=9 {
        set(&mut world.a2, 1, c, "墙");
        set(&mut world.a2, 18, c, "墙");
    }
    set(&mut world.a2, 1, 8, "柜");
    {
        let mut r: usize = 2;
        while r <= 9 {
            set(&mut world.a2, r, 3, "墙");
            set(&mut world.a2, r, 9, "墙");
            if r == 6 {
                r = 9;
            } else {
                r += 1;
            }
        }
    }
    set(&mut world.a2, 6, 1, "墙");
    set(&mut world.a2, 6, 2, "墙");
    set(&mut world.a2, 7, 9, "墙");
    set(&mut world.a2, 7, 1, "墙");
    set(&mut world.a2, 8, 9, "墙");
    set(&mut world.a2, 8, 1, "墙");
    set(&mut world.a2, 7, 1, "柜");
    set(&mut world.a2, 8, 8, "消");
    set(&mut world.a2, 9, 12, "墙");
    set(&mut world.a2, 9, 11, "墙");
    set(&mut world.a2, 9, 10, "墙");
    set(&mut world.a2, 9, 1, "墙");
    set(&mut world.a2, 9, 2, "墙");
    for r in 10..=13 {
        set(&mut world.a2, r, 12, "墙");
        set(&mut world.a2, r, 3, "墙");
        if r > 11 {
            set(&mut world.a2, r, 9, "墙");
        }
    }
    set(&mut world.a2, 12, 10, "墙");
    set(&mut world.a2, 13, 10, "墙");
    set(&mut world.a2, 12, 11, "O ");
    set(&mut world.a2, 13, 11, "电");
    for r in 14..=17 {
        set(&mut world.a2, r, 9, "墙");
        set(&mut world.a2, r, 3, "墙");
    }
    set(&mut world.a2, 16, 9, "O ");
    set(&mut world.a2, 15, 8, "墙");
    set(&mut world.a2, 9, 4, "墙");
    set(&mut world.a2, 7, 3, "墙");

    // ---------- 地图 a3：楼梯间 6x8 ----------
    world.a3 = make_map(6, 8);
    for c in 1..=6 {
        set(&mut world.a3, 5, c, "墙");
        set(&mut world.a3, 1, c, "墙");
    }
    for r in 2..=4 {
        set(&mut world.a3, r, 7, "墙");
        set(&mut world.a3, r, 6, "墙");
        set(&mut world.a3, r, 1, "墙");
    }
    set(&mut world.a3, 3, 1, "门");
    set(&mut world.a3, 3, 6, "O ");
    set(&mut world.a3, 3, 7, "电");

    // ---------- 地图 a4：大校园 31x31 ----------
    world.a4 = make_map(31, 31);
    for c in 1..=30 {
        set(&mut world.a4, 30, c, "墙");
        set(&mut world.a4, 1, c, "墙");
    }
    for r in 2..=30 {
        set(&mut world.a4, r, 30, "墙");
        set(&mut world.a4, r, 1, "墙");
    }
    set(&mut world.a4, 14, 30, "大");
    set(&mut world.a4, 1, 14, "大");
    set(&mut world.a4, 15, 30, "门");
    set(&mut world.a4, 1, 15, "门");

    // 教学楼区域
    for c in 5..=10 {
        set(&mut world.a4, 12, c, "墙");
        set(&mut world.a4, 4, c, "墙");
    }
    for r in 5..=12 {
        set(&mut world.a4, r, 10, "墙");
        set(&mut world.a4, r, 5, "墙");
    }
    set(&mut world.a4, 12, 8, "  ");
    set(&mut world.a4, 12, 8, "O ");
    set(&mut world.a4, 7, 7, "教");
    set(&mut world.a4, 8, 7, "学");
    set(&mut world.a4, 9, 7, "楼");

    // 食堂区域
    for c in 19..=23 {
        set(&mut world.a4, 11, c, "墙");
        set(&mut world.a4, 4, c, "墙");
    }
    for r in 5..=11 {
        set(&mut world.a4, r, 23, "墙");
        set(&mut world.a4, r, 19, "墙");
    }
    set(&mut world.a4, 10, 19, "门");
    set(&mut world.a4, 7, 21, "食");
    set(&mut world.a4, 8, 21, "堂");

    // 宿舍楼区域
    set(&mut world.a4, 6, 16, "墙");
    set(&mut world.a4, 6, 13, "墙");
    set(&mut world.a4, 11, 16, "墙");
    set(&mut world.a4, 11, 13, "墙");
    for c in 24..=26 {
        set(&mut world.a4, 11, c, "墙");
        set(&mut world.a4, 5, c, "墙");
    }
    for r in 6..=11 {
        set(&mut world.a4, r, 26, "墙");
    }
    set(&mut world.a4, 6, 24, "女");
    set(&mut world.a4, 19, 24, "男");
    set(&mut world.a4, 20, 24, "生");
    set(&mut world.a4, 7, 24, "生");
    set(&mut world.a4, 21, 24, "宿");
    set(&mut world.a4, 8, 24, "宿");
    set(&mut world.a4, 22, 24, "舍");
    set(&mut world.a4, 9, 24, "舍");
    set(&mut world.a4, 9, 26, "O ");

    // 图书馆区域
    for c in 2..=6 {
        set(&mut world.a4, 24, c, "墙");
        set(&mut world.a4, 17, c, "墙");
    }
    for r in 18..=29 {
        set(&mut world.a4, r, 6, "墙");
    }
    set(&mut world.a4, 19, 3, "图");
    set(&mut world.a4, 20, 3, "书");
    set(&mut world.a4, 21, 3, "馆");
    set(&mut world.a4, 17, 5, "门");

    // 明礼堂区域
    for c in 10..=16 {
        set(&mut world.a4, 23, c, "墙");
        set(&mut world.a4, 16, c, "墙");
    }
    for r in 17..=23 {
        set(&mut world.a4, r, 16, "墙");
        set(&mut world.a4, r, 10, "墙");
    }
    set(&mut world.a4, 18, 13, "明");
    set(&mut world.a4, 19, 13, "礼");
    set(&mut world.a4, 20, 13, "堂");
    set(&mut world.a4, 23, 15, "门");
    set(&mut world.a4, 16, 15, "门");

    // 体育馆区域
    set(&mut world.a4, 25, 3, "墙");
    set(&mut world.a4, 26, 3, "墙");
    set(&mut world.a4, 28, 2, "墙");
    set(&mut world.a4, 28, 3, "墙");
    set(&mut world.a4, 28, 4, "墙");
    for c in 20..=26 {
        set(&mut world.a4, 28, c, "墙");
        set(&mut world.a4, 18, c, "墙");
    }
    for r in 19..=28 {
        set(&mut world.a4, r, 26, "墙");
        set(&mut world.a4, r, 20, "墙");
    }
    for r in 19..=24 {
        set(&mut world.a4, r, 23, "墙");
    }
    set(&mut world.a4, 24, 23, "墙");
    set(&mut world.a4, 24, 24, "墙");
    set(&mut world.a4, 24, 25, "墙");
    set(&mut world.a4, 23, 22, "游");
    set(&mut world.a4, 24, 22, "泳");
    set(&mut world.a4, 25, 22, "馆");
    set(&mut world.a4, 22, 26, "O ");
    set(&mut world.a4, 24, 14, "墙");

    // 体育办公室区域
    for c in 10..=16 {
        set(&mut world.a4, 28, c, "墙");
        set(&mut world.a4, 25, c, "墙");
    }
    set(&mut world.a4, 26, 16, "墙");
    set(&mut world.a4, 26, 10, "墙");
    set(&mut world.a4, 27, 16, "墙");
    set(&mut world.a4, 27, 10, "墙");
    set(&mut world.a4, 26, 26, "门");
    set(&mut world.a4, 19, 20, "门");
    set(&mut world.a4, 26, 2, "O ");
    set(&mut world.a4, 26, 11, "体");
    set(&mut world.a4, 26, 12, "育");
    set(&mut world.a4, 26, 13, "办");
    set(&mut world.a4, 26, 14, "公");
    set(&mut world.a4, 26, 15, "室");
    set(&mut world.a4, 25, 13, "门");
    set(&mut world.a4, 13, 30, "亭");
    set(&mut world.a4, 1, 13, "亭");

    // ---------- 地图 a5：图书馆 14x13 ----------
    world.a5 = make_map(14, 13);
    for c in 1..=12 {
        set(&mut world.a5, 13, c, "墙");
        set(&mut world.a5, 1, c, "墙");
    }
    for r in 2..=13 {
        set(&mut world.a5, r, 12, "墙");
        set(&mut world.a5, r, 1, "墙");
    }
    set(&mut world.a5, 1, 11, "  ");
    for c in (4..=10).step_by(2) {
        set(&mut world.a5, 3, c, "墙");
        set(&mut world.a5, 2, c, "墙");
    }
    for c in (3..=9).step_by(2) {
        for r in 5..=10 {
            set(&mut world.a5, r, c, "墙");
        }
    }
    for c in 3..=10 {
        set(&mut world.a5, 7, c, "墙");
    }
    for c in (4..=10).step_by(2) {
        set(&mut world.a5, 12, c, "墙");
        set(&mut world.a5, 11, c, "墙");
    }
    set(&mut world.a5, 13, 11, "柜");
    set(&mut world.a5, 13, 2, "柜");
    set(&mut world.a5, 11, 2, "墙");
    set(&mut world.a5, 1, 11, "O ");

    // ---------- 地图 a6：游泳馆（体育馆）30x16 ----------
    world.a6 = make_map(30, 16);
    for c in 1..=15 {
        set(&mut world.a6, 29, c, "墙");
        set(&mut world.a6, 1, c, "墙");
    }
    for r in 2..=29 {
        set(&mut world.a6, r, 1, "墙");
        if r > 23 {
            set(&mut world.a6, r, 15, "墙");
        }
    }
    set(&mut world.a6, 2, 2, "书");
    set(&mut world.a6, 2, 3, "书");
    set(&mut world.a6, 2, 4, "书");
    for r in 2..=4 {
        set(&mut world.a6, r, 10, "书");
        set(&mut world.a6, r, 7, "书");
        set(&mut world.a6, r, 5, "书");
    }
    for c in 4..=7 {
        set(&mut world.a6, 9, c, "墙");
        set(&mut world.a6, 6, c, "墙");
    }
    set(&mut world.a6, 7, 7, "墙");
    set(&mut world.a6, 7, 4, "墙");
    set(&mut world.a6, 2, 11, "墙");
    set(&mut world.a6, 2, 6, "墙");
    set(&mut world.a6, 3, 11, "墙");
    set(&mut world.a6, 3, 6, "墙");
    for c in 11..=14 {
        set(&mut world.a6, 10, c, "墙");
    }
    for kk in 9..=23 {
        set(&mut world.a6, kk, 9, "墙");
        if kk > 11 {
            let cc = ((kk - 12) >> 1) + 9;
            set(&mut world.a6, kk, cc, "墙");
        }
    }
    set(&mut world.a6, 10, 10, "门");
    for r in 9..=21 {
        set(&mut world.a6, r, 4, "墙");
    }
    for r in 9..=16 {
        set(&mut world.a6, r, 7, "墙");
    }
    for c in 6..=8 {
        set(&mut world.a6, 20, c, "墙");
        set(&mut world.a6, 18, c, "墙");
        set(&mut world.a6, 17, c, "墙");
        set(&mut world.a6, 15, c, "墙");
    }
    set(&mut world.a6, 16, 8, "墙");
    set(&mut world.a6, 18, 9, "墙");
    set(&mut world.a6, 19, 9, "墙");
    set(&mut world.a6, 20, 9, "墙");
    set(&mut world.a6, 13, 5, "墙");
    set(&mut world.a6, 11, 6, "墙");
    set(&mut world.a6, 29, 9, "柜");
    set(&mut world.a6, 10, 6, "柜");
    set(&mut world.a6, 22, 11, "墙");
    set(&mut world.a6, 21, 11, "墙");
    set(&mut world.a6, 21, 10, "墙");
    set(&mut world.a6, 20, 10, "墙");
    for c in 4..=10 {
        set(&mut world.a6, 24, c, "墙");
    }
    for r in 25..=29 {
        set(&mut world.a6, r, 10, "墙");
        set(&mut world.a6, r, 4, "墙");
    }
    set(&mut world.a6, 25, 4, "O ");
    set(&mut world.a6, 1, 13, "O ");
    for r in 24..=29 {
        set(&mut world.a6, r, 14, "书");
    }
    set(&mut world.a6, 27, 12, "桌");
    set(&mut world.a6, 26, 12, "桌");
    set(&mut world.a6, 26, 6, "桌");
    set(&mut world.a6, 26, 7, "桌");
    set(&mut world.a6, 26, 8, "桌");
    set(&mut world.a6, 27, 6, "桌");
    set(&mut world.a6, 27, 7, "桌");
    set(&mut world.a6, 27, 8, "桌");

    // ---------- 按难度放置 NPC ----------
    // a2（走廊）：宿管
    if core.lv == 1 {
        world.a2npc.push(npc(9, 8, "宿"));
    } else if core.lv == 2 {
        world.a2npc.push(npc(2, 4, "宿"));
        world.a2npc.push(npc(9, 8, "宿"));
    } else {
        world.a2npc.push(npc(7, 2, "宿"));
        world.a2npc.push(npc(9, 8, "宿"));
        world.a2npc.push(npc(2, 8, "宿"));
    }
    // a4（校园）：保安/老师/校长
    if core.lv == 1 {
        world.a4npc.push(npc(1, 13, "保"));
        world.a4npc.push(npc(13, 30, "保"));
        world.a4npc.push(npc(8, 13, "师"));
        world.a4npc.push(npc(10, 28, "师"));
        world.a4npc.push(npc(20, 8, "师"));
        world.a4npc.push(npc(29, 23, "师"));
        world.a4npc.push(npc(12, 16, "师"));
        world.a4npc.push(npc(1, 14, "校"));
    } else if core.lv == 2 {
        world.a4npc.push(npc(1, 13, "保"));
        world.a4npc.push(npc(13, 30, "保"));
        world.a4npc.push(npc(20, 8, "师"));
        world.a4npc.push(npc(10, 28, "师"));
        world.a4npc.push(npc(5, 12, "师"));
        world.a4npc.push(npc(14, 19, "师"));
        world.a4npc.push(npc(29, 23, "师"));
        world.a4npc.push(npc(12, 3, "师"));
        world.a4npc.push(npc(1, 14, "校"));
    } else {
        world.a4npc.push(npc(1, 13, "保"));
        world.a4npc.push(npc(13, 30, "保"));
        world.a4npc.push(npc(5, 12, "师"));
        world.a4npc.push(npc(8, 17, "师"));
        world.a4npc.push(npc(10, 28, "师"));
        world.a4npc.push(npc(14, 19, "师"));
        world.a4npc.push(npc(23, 8, "师"));
        world.a4npc.push(npc(28, 19, "师"));
        world.a4npc.push(npc(12, 3, "师"));
        world.a4npc.push(npc(1, 14, "校"));
    }
    // a5（图书馆）：老师
    if core.lv == 1 {
        world.a5npc.push(npc(12, 11, "师"));
    } else if core.lv == 2 {
        world.a5npc.push(npc(12, 3, "师"));
    } else {
        world.a5npc.push(npc(4, 2, "师"));
        world.a5npc.push(npc(12, 2, "师"));
    }
    // a6（游泳馆）：保安/老师
    if core.lv == 1 {
        world.a6npc.push(npc(28, 9, "保"));
        world.a6npc.push(npc(8, 6, "师"));
        world.a6npc.push(npc(16, 7, "师"));
    } else if core.lv == 2 {
        world.a6npc.push(npc(28, 9, "保"));
        world.a6npc.push(npc(8, 6, "师"));
        world.a6npc.push(npc(16, 7, "师"));
        world.a6npc.push(npc(24, 11, "师"));
    } else {
        world.a6npc.push(npc(28, 9, "保"));
        world.a6npc.push(npc(8, 6, "师"));
        world.a6npc.push(npc(16, 7, "师"));
        world.a6npc.push(npc(19, 7, "师"));
        world.a6npc.push(npc(24, 11, "师"));
    }
}

// ---------------------------------------------------------------------------
// 渲染一帧
// ---------------------------------------------------------------------------

fn coutt(core: &mut Core, map: &Map, x: i32, y: i32, bu: i32) {
    if core.cd_o {
        return;
    }

    let h = map.len() as i32;
    let w = map[0].len() as i32;
    let mut frame = String::new();
    frame.push_str("\x1b[2J\x1b[H");

    // ---- 体力行 ----
    if core.bli <= 1000.0 {
        frame.push_str(col(14));
        frame.push_str("体力：");
        if core.li < 1.0 {
            frame.push_str(col(12));
        }
        frame.push_str(&format!("{:.1}", core.li));
        frame.push_str(col(14));
        frame.push_str(&format!("/{:.1}\r\n", core.bli));
        frame.push_str(col(7));
    } else {
        frame.push_str(col(14));
        frame.push_str("体力：∞/∞\r\n");
        frame.push_str(col(7));
        core.li = core.bli;
    }

    // ---- 速度行 ----
    frame.push_str(col(14));
    frame.push_str("当前速度:");
    if core.way == 1 {
        frame.push_str(col(2));
        frame.push_str("走路");
    } else if core.way == 2 {
        frame.push_str(col(6));
        frame.push_str("跑步");
    } else {
        frame.push_str(col(4));
        frame.push_str("疾跑");
    }
    frame.push_str(col(14));
    if bu != core.way {
        frame.push_str("(运动中)");
    }
    frame.push_str("\r\n");
    frame.push_str(col(7));

    // ---- 以玩家为中心的 7x7 视野，裁剪到地图内部 ----
    let col_l = if y - 3 > 0 { y - 3 } else { 1 };
    let col_r = if y + 3 < w - 1 { y + 3 } else { w - 1 };
    let row_l = if x - 3 > 0 { x - 3 } else { 1 };
    let row_r = if x + 3 < h - 1 { x + 3 } else { h - 1 };

    frame.push('+');
    for _ in col_l..=col_r {
        frame.push_str("--");
    }
    frame.push_str("+\r\n");

    for r in row_l..=row_r {
        frame.push('|');
        for c in col_l..=col_r {
            let cell = map[r as usize][c as usize].as_str();
            if cell != "  " {
                if core.map1 == 4 {
                    if cell == "亭" {
                        frame.push_str(col(1));
                    } else {
                        frame.push_str(col(8));
                    }
                }
                if cell == "书" {
                    frame.push_str(col(8));
                }
                if cell == "墙" {
                    frame.push_str(col(15));
                }
                if cell == "我" {
                    frame.push_str(col(12));
                }
                if (cell == "宿" && core.map1 != 4) || cell == "师" || cell == "保" {
                    frame.push_str(col(4));
                }
                if cell == "无" {
                    frame.push_str(col(8));
                }
                if cell == "柜" || cell == "桌" {
                    frame.push_str(col(6));
                }
                if cell == "大" || cell == "门" || cell == "O " {
                    frame.push_str(col(10));
                }
                if core.map1 == 1 && cell == "床" {
                    frame.push_str(col(9));
                }
                if core.map1 <= 3 && cell == "电" {
                    frame.push_str(col(8));
                }
                frame.push_str(cell);
                frame.push_str(col(7));
            } else {
                frame.push_str("  ");
            }
        }
        frame.push_str("|\r\n");
    }

    frame.push('+');
    for _ in col_l..=col_r {
        frame.push_str("--");
    }
    frame.push_str("+\r\n");
    frame.push_str(gamekit::color::RESET);

    emit(&frame);
    core.start_end.push(frame);
}

// ---------------------------------------------------------------------------
// 存档名字输入 / 读档编号输入
// ---------------------------------------------------------------------------

fn read_save_name() -> String {
    let mut name = String::new();
    loop {
        match gamekit::read_key() {
            Some(KeyCode::Enter) => break,
            Some(KeyCode::Backspace) => {
                if !name.is_empty() {
                    gamekit::clear_screen();
                    name.pop();
                    emit(&format!("请输入存档名字:{}", name));
                    gamekit::sleep_ms(150);
                }
            }
            Some(KeyCode::Char(c)) => {
                if c.is_ascii_alphanumeric() {
                    emit(&c.to_string());
                    name.push(c);
                    gamekit::sleep_ms(150);
                }
            }
            _ => {}
        }
    }
    name
}

fn read_save_choice(saves: &[Save]) -> Option<usize> {
    let mut num = String::new();
    loop {
        match gamekit::read_key() {
            Some(KeyCode::Char(c)) if c.is_ascii_digit() => {
                if c != '0' || !num.is_empty() {
                    emit(&c.to_string());
                    num.push(c);
                    gamekit::sleep_ms(150);
                }
            }
            Some(KeyCode::Backspace) => {
                if !num.is_empty() {
                    gamekit::clear_screen();
                    num.pop();
                    for (i, save) in saves.iter().enumerate() {
                        emit(&format!("{}.{}\r\n", i + 1, save.name));
                    }
                    emit(&format!("请选择存档：{}", num));
                    gamekit::sleep_ms(150);
                }
            }
            Some(KeyCode::Enter) => break,
            _ => {}
        }
    }
    if num.is_empty() {
        return None;
    }
    match num.parse::<usize>() {
        Ok(n) if n >= 1 && n <= saves.len() => Some(n - 1),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// 玩家移动
// ---------------------------------------------------------------------------

fn move_player(
    core: &mut Core,
    world: &mut World,
    map_id: i32,
    x: &mut i32,
    y: &mut i32,
    an: &mut bool,
    bu: &mut i32,
    a: &mut String,
    keys: &FrameKeys,
) {
    let g = core.map1;

    // 读档后第一帧：把玩家放到存档位置并渲染
    if core.cd_o {
        *x = core.cd_x;
        *y = core.cd_y;
        *a = core.cd_a.clone();
        core.cd_o = false;
        let map = map_of(world, map_id);
        coutt(core, map, *x, *y, *bu);
        return;
    }

    if keys.w {
        let map = map_of(world, map_id);
        let target = map_cell(map, *x - 1, *y);
        if target != "  " && target != "O " {
            return;
        }
        let old = a.clone();
        set_map_cell(map, *x, *y, &old);
        *x -= 1;
        *a = map_cell(map, *x, *y).to_string();
        set_map_cell(map, *x, *y, "我");
        *an = true;
        *bu -= 1;
        gamekit::sleep_ms(150);
        return;
    }
    if keys.s {
        let map = map_of(world, map_id);
        let target = map_cell(map, *x + 1, *y);
        if target != "  " && target != "O " {
            return;
        }
        let old = a.clone();
        set_map_cell(map, *x, *y, &old);
        *x += 1;
        *a = map_cell(map, *x, *y).to_string();
        set_map_cell(map, *x, *y, "我");
        *an = true;
        *bu -= 1;
        gamekit::sleep_ms(150);
        return;
    }
    if keys.a {
        let map = map_of(world, map_id);
        let target = map_cell(map, *x, *y - 1);
        if target != "  " && target != "O " && target != "床" {
            return;
        }
        let old = a.clone();
        set_map_cell(map, *x, *y, &old);
        *y -= 1;
        *a = map_cell(map, *x, *y).to_string();
        set_map_cell(map, *x, *y, "我");
        *an = true;
        *bu -= 1;
        gamekit::sleep_ms(150);
        return;
    }
    if keys.d {
        let map = map_of(world, map_id);
        let target = map_cell(map, *x, *y + 1);
        if target != "  " && target != "O " && target != "床" {
            return;
        }
        let old = a.clone();
        set_map_cell(map, *x, *y, &old);
        *y += 1;
        *a = map_cell(map, *x, *y).to_string();
        set_map_cell(map, *x, *y, "我");
        *an = true;
        *bu -= 1;
        gamekit::sleep_ms(150);
        return;
    }
    if keys.q {
        if g == core.map3 || *bu != core.way {
            emit("无法存档");
            return;
        }
        gamekit::clear_screen();
        emit("请输入存档名字:");
        gamekit::sleep_ms(150);
        let name = read_save_name();

        let save = Save {
            name,
            map1: g,
            map2: core.map3,
            x: *x,
            y: *y,
            a: a.clone(),
            lv: core.lv,
            a1: world.a1.clone(),
            a2: world.a2.clone(),
            a3: world.a3.clone(),
            a4: world.a4.clone(),
            a5: world.a5.clone(),
            a6: world.a6.clone(),
            wd: core.wd.clone(),
            a1npc: world.a1npc.clone(),
            a2npc: world.a2npc.clone(),
            a3npc: world.a3npc.clone(),
            a4npc: world.a4npc.clone(),
            a5npc: world.a5npc.clone(),
            a6npc: world.a6npc.clone(),
            li: core.li,
            bli: core.bli,
            start_end: core.start_end.clone(),
        };
        core.cd.push(save);
        emit("\r\n存档成功");
        gamekit::sleep_ms(800);
        let map = map_of(world, map_id);
        coutt(core, map, *x, *y, *bu);
    }
}

fn speed(core: &mut Core, s: &mut i32, keys: &FrameKeys) {
    if keys.key1 {
        if *s == core.way && core.way != 1 {
            *s = 1;
            core.way = 1;
            emitln("已切换为走路");
            core.start_end.push("已切换为走路\r\n".to_string());
        }
        gamekit::sleep_ms(150);
        return;
    }
    if keys.key2 {
        if *s == core.way && core.way != 2 {
            *s = 2;
            core.way = 2;
            emitln("已切换为跑步");
            core.start_end.push("已切换为跑步\r\n".to_string());
        }
        gamekit::sleep_ms(150);
        return;
    }
    if keys.key3 {
        if *s == core.way && core.way != 3 {
            *s = 3;
            core.way = 3;
            emitln("已切换为疾跑");
            core.start_end.push("已切换为疾跑\r\n".to_string());
        }
        gamekit::sleep_ms(150);
    }
}

// ---------------------------------------------------------------------------
// NPC 移动
// ---------------------------------------------------------------------------

fn chaser_two_step(core: &mut Core, map: &mut Map, n: &mut Npc, x: i32, y: i32, cost: f64) {
    for _step in 0..2 {
        let dx = n.x - x;
        let mut dy = n.y - y;
        if dx.abs() >= dy.abs() {
            let d = if x == n.x { 1 } else { dx.abs() };
            if map_cell(map, n.x - dx / d, n.y) == "  " {
                if n.x != x {
                    if map_cell(map, n.x, n.y) == n.s.as_str() {
                        set_map_cell(map, n.x, n.y, "  ");
                    }
                    n.x = n.x - dx / dx.abs();
                    let ns = n.s.clone();
                    set_map_cell(map, n.x, n.y, &ns);
                    core.li -= cost;
                    continue;
                } else {
                    dy = n.y - y;
                }
            } else {
                dy = n.y - y;
            }
        }
        let d = if y == n.y { 1 } else { dy.abs() };
        if map_cell(map, n.x, n.y - dy / d) == "  " && n.y != y {
            if map_cell(map, n.x, n.y) == n.s.as_str() {
                set_map_cell(map, n.x, n.y, "  ");
            }
            n.y = n.y - dy / dy.abs();
            let ns = n.s.clone();
            set_map_cell(map, n.x, n.y, &ns);
            core.li -= cost;
        } else {
            let d2 = if x == n.x { 1 } else { dx.abs() };
            if map_cell(map, n.x - dx / d2, n.y) == "  " {
                if n.x == x {
                    continue;
                }
                if map_cell(map, n.x, n.y) == n.s.as_str() {
                    set_map_cell(map, n.x, n.y, "  ");
                }
                n.x = n.x - dx / dx.abs();
                let ns = n.s.clone();
                set_map_cell(map, n.x, n.y, &ns);
                core.li -= cost;
            }
        }
    }
}

fn chaser_one_step(
    core: &mut Core,
    map: &mut Map,
    n: &mut Npc,
    x: i32,
    y: i32,
    dx: i32,
    mut dy: i32,
    cost: f64,
) {
    let mut skip_vertical = false;
    if dx.abs() >= dy.abs() {
        let d = if x == n.x { 1 } else { dx.abs() };
        if map_cell(map, n.x - dx / d, n.y) == "  " {
            if n.x != x {
                if map_cell(map, n.x, n.y) == n.s.as_str() {
                    set_map_cell(map, n.x, n.y, "  ");
                }
                n.x = n.x - dx / dx.abs();
                let ns = n.s.clone();
                set_map_cell(map, n.x, n.y, &ns);
                core.li -= cost;
                skip_vertical = true;
            } else {
                dy = n.y - y;
            }
        } else {
            dy = n.y - y;
        }
    }
    if !skip_vertical {
        let d = if y == n.y { 1 } else { dy.abs() };
        if map_cell(map, n.x, n.y - dy / d) == "  " && n.y != y {
            if map_cell(map, n.x, n.y) == n.s.as_str() {
                set_map_cell(map, n.x, n.y, "  ");
            }
            n.y = n.y - dy / dy.abs();
            let ns = n.s.clone();
            set_map_cell(map, n.x, n.y, &ns);
            core.li -= cost;
        } else {
            let d2 = if x == n.x { 1 } else { dx.abs() };
            if map_cell(map, n.x - dx / d2, n.y) == "  " {
                if n.x == x {
                    return;
                }
                if map_cell(map, n.x, n.y) == n.s.as_str() {
                    set_map_cell(map, n.x, n.y, "  ");
                }
                n.x = n.x - dx / dx.abs();
                let ns = n.s.clone();
                set_map_cell(map, n.x, n.y, &ns);
                core.li -= cost;
            }
        }
    }
}

fn npcmove(core: &mut Core, map: &mut Map, npcs: &mut Vec<Npc>, x: i32, y: i32) -> bool {
    for i in 0..npcs.len() {
        let s = npcs[i].s.clone();

        if s == "校" {
            if !core.wd.contains(" 大门钥匙 ") {
                continue;
            }
            for _step in 0..2 {
                chaser_two_step(core, map, &mut npcs[i], x, y, 0.05);
            }
            let n = &npcs[i];
            if (n.x - x).abs() <= 1 && (n.y - y).abs() <= 1 {
                return true;
            }
            continue;
        }

        if s == "保" {
            {
                let n = &npcs[i];
                if (n.x - x).abs() + (n.y - y).abs() > 6 {
                    continue;
                }
            }
            for _step in 0..2 {
                chaser_two_step(core, map, &mut npcs[i], x, y, 0.05);
            }
            let n = &npcs[i];
            if (n.x - x).abs() <= 1 && (n.y - y).abs() <= 1 {
                return true;
            }
            continue;
        }

        // 老师 / 宿管：距离 <=4 时追 1 步
        let (dx, dy) = {
            let n = &npcs[i];
            (n.x - x, n.y - y)
        };
        if dx.abs() + dy.abs() > 4 {
            continue;
        }
        chaser_one_step(core, map, &mut npcs[i], x, y, dx, dy, 0.1);
        let n = &npcs[i];
        if (n.x - x).abs() <= 1 && (n.y - y).abs() <= 1 {
            return true;
        }
    }
    false
}

fn settle_stamina(core: &mut Core) {
    if core.way == 1 {
        core.li = (core.li + 0.1).min(core.bli);
    } else {
        let cost = if core.way == 2 { 0.5 } else { 1.0 };
        core.li = (core.li - cost).max(0.0);
    }
}

// ---------------------------------------------------------------------------
// 关卡 1：宿舍（8x8）
// ---------------------------------------------------------------------------

fn f1(core: &mut Core, world: &mut World, o: i32) -> i32 {
    gamekit::sleep_ms(500);
    core.way = 1;
    let mut c = 1;
    let mut x: i32;
    let mut y: i32;
    let mut an;
    let mut a: String;

    if core.cd_o {
        // 回档后由 cd_o 机制恢复位置，不再改写已恢复的存档地图
        x = 0;
        y = 0;
        a = "  ".to_string();
    } else if o == 1 {
        x = 4;
        y = 6;
        world.a1[4][6] = "我".to_string();
        a = "床".to_string();
    } else if o == 2 {
        x = 6;
        y = 4;
        world.a1[6][4] = "我".to_string();
        a = "  ".to_string();
    } else {
        x = 0;
        y = 0;
        a = "  ".to_string();
    }

    if core.lv == 1 {
        world.a1[7][4] = "O ".to_string();
    } else {
        an = false;
        coutt(core, &world.a1, x, y, c);
        let mut v6 = 150;
        loop {
            let keys = gamekit::drain_keys();
            if keys.esc {
                return 0;
            }
            move_player(
                core, world, 1, &mut x, &mut y, &mut an, &mut c, &mut a, &keys,
            );
            if an {
                c = 1;
                core.li = (core.li + 0.1).min(core.bli);
                coutt(core, &world.a1, x, y, 1);
                an = false;
                if x == 6 && (y == 3 || y == 5) {
                    a = "无".to_string();
                    emit("获得1瓶饮料,体力上限+1");
                    core.bli += 1.0;
                    core.li += 1.0;
                }
            }
            gamekit::sleep_ms(30);
            v6 -= 1;
            if v6 <= 0 {
                break;
            }
        }

        world.a1[7][4] = "宿".to_string();
        coutt(core, &world.a1, x, y, c);
        if x == 4 && y == 6 {
            gamekit::sleep_ms(500);
            world.a1[7][4] = "O ".to_string();
            world.a1[6][4] = "宿".to_string();
            coutt(core, &world.a1, x, y, c);
            gamekit::sleep_ms(500);
            world.a1[6][4] = "  ".to_string();
            world.a1[6][3] = "宿".to_string();
            coutt(core, &world.a1, x, y, c);
            emit("宿检查中...");
            gamekit::sleep_ms(1000);
            world.a1[6][3] = "无".to_string();
            world.a1[6][4] = "宿".to_string();
            coutt(core, &world.a1, x, y, c);
            gamekit::sleep_ms(500);
            world.a1[6][4] = "  ".to_string();
            world.a1[6][5] = "宿".to_string();
            coutt(core, &world.a1, x, y, c);
            emit("宿检查中...");
            gamekit::sleep_ms(1000);
            world.a1[6][5] = "无".to_string();
            world.a1[6][4] = "宿".to_string();
            coutt(core, &world.a1, x, y, c);
            gamekit::sleep_ms(500);
            world.a1[6][4] = "  ".to_string();
            world.a1[7][4] = "宿".to_string();
            coutt(core, &world.a1, x, y, c);
            gamekit::sleep_ms(500);
            world.a1[7][4] = "O ".to_string();
        } else {
            emitln("你被宿发现没有上自己的床了");
            return 0;
        }
    }

    an = false;
    coutt(core, &world.a1, x, y, c);
    loop {
        let keys = gamekit::drain_keys();
        if keys.esc {
            return 0;
        }
        move_player(
            core, world, 1, &mut x, &mut y, &mut an, &mut c, &mut a, &keys,
        );
        if an {
            c = 1;
            core.li = (core.li + 0.1).min(core.bli);
            coutt(core, &world.a1, x, y, 1);
            an = false;
            if x == 6 && (y == 3 || y == 5) {
                a = "无".to_string();
                emit("获得1瓶饮料,体力上限+1");
                core.bli += 1.0;
                core.li += 1.0;
            }
        }
        if x == 7 && y == 4 {
            coutt(core, &world.a1, 7, 4, c);
            world.a1[x as usize][y as usize] = "O ".to_string();
            return 2;
        }
        gamekit::sleep_ms(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 2：宿舍楼走廊（19x13）
// ---------------------------------------------------------------------------

fn f2(core: &mut Core, world: &mut World, o: i32) -> i32 {
    gamekit::sleep_ms(500);
    let mut x: i32;
    let mut y: i32;
    let mut an = false;
    let mut a = "  ".to_string();
    if core.cd_o {
        x = 0;
        y = 0;
    } else if o == 1 {
        x = 16;
        y = 8;
        world.a2[16][8] = "我".to_string();
    } else if o == 3 {
        x = 11;
        y = 11;
        world.a2[11][11] = "我".to_string();
    } else {
        x = 0;
        y = 0;
    }
    let mut c = core.way;
    coutt(core, &world.a2, x, y, core.way);

    loop {
        if an {
            let mut v2 = c;
            if c != 0 {
                if core.li <= 0.0 {
                    coutt(core, &world.a2, x, y, v2);
                    emitln("你体力不足");
                    return 0;
                }
            } else {
                if npcmove(core, &mut world.a2, &mut world.a2npc, x, y) {
                    coutt(core, &world.a2, x, y, c);
                    return 0;
                }
                v2 = core.way;
                settle_stamina(core);
                c = core.way;
                if core.li <= 0.0 {
                    coutt(core, &world.a2, x, y, v2);
                    emitln("你体力不足");
                    return 0;
                }
            }
            coutt(core, &world.a2, x, y, v2);
            an = false;
            if y == 2 && x == 7 {
                core.wd += "宿舍门禁卡 ";
                a = "无".to_string();
                emitln("获得宿舍门禁卡");
            }
            if y == 8 && x == 2 {
                core.wd += "体育办公室钥匙 ";
                a = "无".to_string();
                emitln("获得体育办公室钥匙");
            }
        }
        let keys = gamekit::drain_keys();
        if keys.esc {
            return 0;
        }
        move_player(
            core, world, 2, &mut x, &mut y, &mut an, &mut c, &mut a, &keys,
        );
        speed(core, &mut c, &keys);
        if x == 16 {
            if y == 9 {
                coutt(core, &world.a2, 16, 9, c);
                world.a2[x as usize][y as usize] = "O ".to_string();
                return 1;
            }
        } else if x == 12 && y == 11 {
            coutt(core, &world.a2, 12, 11, c);
            world.a2[x as usize][y as usize] = "O ".to_string();
            return 3;
        }
        gamekit::sleep_ms(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 3：楼梯间（6x8）
// ---------------------------------------------------------------------------

fn f3(core: &mut Core, world: &mut World, o: i32) -> i32 {
    gamekit::sleep_ms(500);
    core.way = 1;
    let mut x: i32;
    let mut y: i32;
    let mut an = false;
    let mut c = 1;
    let mut a = "  ".to_string();
    if core.cd_o {
        x = 0;
        y = 0;
    } else if o == 2 {
        x = 3;
        y = 5;
        world.a3[3][5] = "我".to_string();
    } else if o == 4 {
        x = 3;
        y = 2;
        world.a3[3][2] = "我".to_string();
    } else {
        x = 0;
        y = 0;
    }
    coutt(core, &world.a3, x, y, 1);

    loop {
        if an {
            c = 1;
            if y == 2 && x == 3 {
                if world.a3[3][1] != "O " && core.wd.contains(" 宿舍门禁卡 ") {
                    world.a3[3][1] = "O ".to_string();
                }
                core.li = (core.li + 0.1).min(core.bli);
                coutt(core, &world.a3, x, y, c);
                if world.a3[3][1] != "O " {
                    emitln("需要宿舍门禁卡");
                }
            } else {
                core.li = (core.li + 0.1).min(core.bli);
                coutt(core, &world.a3, x, y, 1);
            }
            an = false;
        }
        let keys = gamekit::drain_keys();
        if keys.esc {
            return 0;
        }
        move_player(
            core, world, 3, &mut x, &mut y, &mut an, &mut c, &mut a, &keys,
        );
        if x == 3 {
            if y == 6 {
                coutt(core, &world.a3, 3, 6, c);
                world.a3[x as usize][y as usize] = "O ".to_string();
                return 2;
            }
            if y == 1 {
                coutt(core, &world.a3, 3, 1, c);
                world.a3[x as usize][y as usize] = "O ".to_string();
                return 4;
            }
        }
        gamekit::sleep_ms(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 4：大校园（31x31）
// ---------------------------------------------------------------------------

fn f4(core: &mut Core, world: &mut World, o: i32) -> i32 {
    gamekit::sleep_ms(500);
    let mut x: i32;
    let mut y: i32;
    if core.cd_o {
        x = 0;
        y = 0;
    } else {
        match o {
            3 => {
                x = 22;
                y = 27;
                world.a4[22][27] = "我".to_string();
            }
            5 => {
                x = 24;
                y = 13;
                world.a4[24][13] = "我".to_string();
            }
            6 => {
                x = 16;
                y = 5;
                world.a4[16][5] = "我".to_string();
            }
            _ => {
                x = 0;
                y = 0;
            }
        }
    }
    let mut an = false;
    let mut a = "  ".to_string();
    let mut c = core.way;
    coutt(core, &world.a4, x, y, core.way);

    loop {
        if an {
            if c != 0 {
                if core.li <= 0.0 {
                    coutt(core, &world.a4, x, y, c);
                    emitln("你体力不足");
                    return 0;
                }
            } else {
                if npcmove(core, &mut world.a4, &mut world.a4npc, x, y) {
                    coutt(core, &world.a4, x, y, c);
                    return 0;
                }
                settle_stamina(core);
                c = core.way;
                if core.li <= 0.0 {
                    coutt(core, &world.a4, x, y, c);
                    emitln("你体力不足");
                    return 0;
                }
            }
            if y == 13 && x == 24 && world.a4[25][13] != "O " {
                if core.wd.contains(" 体育办公室钥匙 ") {
                    world.a4[25][13] = "O ".to_string();
                }
            }
            if y == 5 && x == 16 && world.a4[17][5] != "O " {
                if core.wd.contains(" 图书馆钥匙 ") {
                    world.a4[17][5] = "O ".to_string();
                }
            }
            if y == 19 && x == 19 && world.a4[19][20] != "O " {
                if core.wd.contains(" 游泳馆钥匙 ") {
                    world.a4[19][20] = "O ".to_string();
                }
            }
            if y == 27 && x == 26 && world.a4[26][26] != "O " {
                if core.wd.contains(" 游泳馆钥匙 ") {
                    world.a4[26][26] = "O ".to_string();
                }
            }
            coutt(core, &world.a4, x, y, c);
            if y == 13 && x == 24 && world.a4[25][13] != "O " {
                emitln("需要体育办公室钥匙");
            }
            if y == 5 && x == 16 && world.a4[17][5] != "O " {
                emitln("需要图书馆钥匙");
            }
            if y == 19 && x == 19 && world.a4[19][20] != "O " {
                emitln("需要游泳馆钥匙");
            }
            if y == 27 && x == 26 && world.a4[26][26] != "O " {
                emitln("需要游泳馆钥匙");
            }
            an = false;
        }
        let keys = gamekit::drain_keys();
        if keys.esc {
            return 0;
        }
        move_player(
            core, world, 4, &mut x, &mut y, &mut an, &mut c, &mut a, &keys,
        );
        speed(core, &mut c, &keys);
        if x == 22 && y == 26 {
            coutt(core, &world.a4, 22, 26, c);
            world.a4[x as usize][y as usize] = "O ".to_string();
            return 3;
        }
        if x == 25 && y == 13 {
            coutt(core, &world.a4, 25, 13, c);
            world.a4[x as usize][y as usize] = "O ".to_string();
            return 5;
        }
        if x == 17 && y == 5 {
            coutt(core, &world.a4, 17, 5, c);
            world.a4[x as usize][y as usize] = "O ".to_string();
            return 6;
        }
        if x == 19 && y == 20 {
            coutt(core, &world.a4, 19, 20, c);
            world.a4[x as usize][y as usize] = "O ".to_string();
            return 7;
        }
        if x == 26 && y == 26 {
            coutt(core, &world.a4, 26, 26, c);
            world.a4[x as usize][y as usize] = "O ".to_string();
            return 8;
        }
        gamekit::sleep_ms(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 5：图书馆（14x13）
// ---------------------------------------------------------------------------

fn f5(core: &mut Core, world: &mut World, o: i32) -> i32 {
    gamekit::sleep_ms(500);
    let mut x: i32;
    let mut y: i32;
    if core.cd_o {
        x = 0;
        y = 0;
    } else if o == 4 {
        x = 2;
        y = 11;
        world.a5[2][11] = "我".to_string();
    } else {
        x = 0;
        y = 0;
    }
    let mut an = false;
    let mut a = "  ".to_string();
    let mut c = core.way;
    coutt(core, &world.a5, x, y, core.way);

    loop {
        if an {
            if c != 0 {
                if core.li <= 0.0 {
                    coutt(core, &world.a5, x, y, c);
                    emitln("你体力不足");
                    return 0;
                }
            } else {
                if npcmove(core, &mut world.a5, &mut world.a5npc, x, y) {
                    coutt(core, &world.a5, x, y, c);
                    return 0;
                }
                settle_stamina(core);
                c = core.way;
                if core.li <= 0.0 {
                    coutt(core, &world.a5, x, y, c);
                    emitln("你体力不足");
                    return 0;
                }
            }
            coutt(core, &world.a5, x, y, c);
            an = false;
            if y == 2 && x == 12 {
                core.wd += "图书馆钥匙 ";
                a = "无".to_string();
                emitln("获得图书馆钥匙");
            }
            if y == 11 && x == 12 {
                a = "无".to_string();
                emitln("这里空空如也");
            }
        }
        let keys = gamekit::drain_keys();
        if keys.esc {
            return 0;
        }
        move_player(
            core, world, 5, &mut x, &mut y, &mut an, &mut c, &mut a, &keys,
        );
        speed(core, &mut c, &keys);
        if x == 1 && y == 11 {
            coutt(core, &world.a5, 1, 11, c);
            world.a5[x as usize][y as usize] = "O ".to_string();
            return 4;
        }
        gamekit::sleep_ms(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 6：游泳馆（30x16）
// ---------------------------------------------------------------------------

fn f6(core: &mut Core, world: &mut World, o: i32) -> i32 {
    gamekit::sleep_ms(500);
    let mut x: i32;
    let mut y: i32;
    if core.cd_o {
        x = 0;
        y = 0;
    } else if o == 4 {
        x = 2;
        y = 13;
        world.a6[2][13] = "我".to_string();
    } else {
        x = 0;
        y = 0;
    }
    let mut an = false;
    let mut a = "  ".to_string();
    let mut c = core.way;
    coutt(core, &world.a6, x, y, core.way);

    loop {
        if an {
            if c != 0 {
                if core.li <= 0.0 {
                    coutt(core, &world.a6, x, y, c);
                    emitln("你体力不足");
                    return 0;
                }
            } else {
                if npcmove(core, &mut world.a6, &mut world.a6npc, x, y) {
                    coutt(core, &world.a6, x, y, c);
                    return 0;
                }
                settle_stamina(core);
                c = core.way;
                if core.li <= 0.0 {
                    coutt(core, &world.a6, x, y, c);
                    emitln("你体力不足");
                    return 0;
                }
            }
            coutt(core, &world.a6, x, y, c);
            an = false;
            if y == 9 && x == 28 {
                core.wd += "游泳馆钥匙 ";
                a = "无".to_string();
                emitln("获得游泳馆钥匙");
            }
            if y == 5 && x == 10 {
                a = "无".to_string();
                emitln("获得1瓶饮料,体力上限+1");
                core.bli += 1.0;
                core.li += 1.0;
            }
        }
        let keys = gamekit::drain_keys();
        if keys.esc {
            return 0;
        }
        move_player(
            core, world, 6, &mut x, &mut y, &mut an, &mut c, &mut a, &keys,
        );
        speed(core, &mut c, &keys);
        if x == 1 && y == 13 {
            coutt(core, &world.a6, 1, 13, c);
            world.a6[x as usize][y as usize] = "O ".to_string();
            return 4;
        }
        gamekit::sleep_ms(30);
    }
}

// ---------------------------------------------------------------------------
// 回放文件生成（跨平台 C++）
// ---------------------------------------------------------------------------

fn escape_cpp(s: &str) -> String {
    let mut out = String::new();
    for ch in s.chars() {
        match ch {
            '\x1b' => out.push_str("\\x1b"),
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

fn write_replay(core: &Core) {
    let mut out = String::new();
    out.push_str("#include <iostream>\r\n#include <thread>\r\n#include <chrono>\r\nusing namespace std;\r\nint main(){\r\n");
    for frame in &core.start_end {
        out.push_str("cout << \"");
        out.push_str(&escape_cpp(frame));
        out.push_str("\";\r\n");
        out.push_str("this_thread::sleep_for(chrono::milliseconds(200));\r\n");
    }
    out.push_str("return 0;\r\n}\r\n");
    let _ = std::fs::write("你的游戏过程.cpp", out);
    emitln("已生成 你的游戏过程.cpp");
}

// ---------------------------------------------------------------------------
// 开场输入
// ---------------------------------------------------------------------------

fn read_start_input() -> String {
    let mut s = String::new();
    loop {
        match gamekit::read_key() {
            Some(KeyCode::Enter) => break,
            Some(KeyCode::Backspace) => {
                if !s.is_empty() {
                    s.pop();
                    emit("\x08 \x08");
                }
            }
            Some(KeyCode::Char(c)) => {
                s.push(c);
                emit(&c.to_string());
            }
            _ => {}
        }
    }
    s
}

fn lv_name(lv: i32) -> &'static str {
    if lv == 1 {
        "简单"
    } else if lv == 2 {
        "正常"
    } else {
        "困难"
    }
}

fn print_menu(lv: i32) {
    emit(&format!(
        "1.开始游戏\r\n\r\n2.修改难度(当前：{})\r\n\r\n3.退出游戏",
        lv_name(lv)
    ));
}

// ---------------------------------------------------------------------------
// 主程序
// ---------------------------------------------------------------------------

fn main() {
    gamekit::init();
    gamekit::set_title("逃离9.4(测试1)");
    gamekit::hide_cursor();

    let _raw = RawMode::enter().expect("需要终端环境（TTY）才能运行本游戏，请直接在终端中运行");

    let startt = "(作者:zengkeman)\n\
彩蛋：\n\
1.开始前输入pl\n\
更新内容：\n\
1.修复存档\n\
游戏规则：\n\
1.无\n\
操作方式：\n\
1.使用WSAD键移动\n\
2.按数字键123可以切换回合移动步数\n\
3.按Q存档\n\
4.按Esc退出游戏\n\
(此游戏纯属娱乐)\n\
按回车开始游戏";

    // 逐字显示开场信息（数字白色，其余黄色；第一行绿色）
    let chars: Vec<char> = startt.chars().collect();
    emit(col(2));
    for i in 0..chars.len() {
        if chars[i] == '\n' && i + 1 < chars.len() {
            let nx = chars[i + 1];
            if nx > '0' && nx <= '9' {
                emit(col(15));
            } else {
                emit(col(14));
            }
        }
        if chars[i] == '\n' {
            emit("\r\n");
        } else {
            emit(&chars[i].to_string());
        }
        gamekit::sleep_ms(10);
    }
    emit(col(7));

    let start = read_start_input();
    gamekit::clear_screen();

    let mut core = Core {
        way: 1,
        li: 1.0,
        bli: 1.0,
        lv: 1,
        map1: 1,
        map2: 1,
        map3: 1,
        wd: " ".to_string(),
        cd: Vec::new(),
        cd_o: false,
        cd_x: 0,
        cd_y: 0,
        cd_a: String::new(),
        zkm: 0,
        pl: 0,
        start_end: Vec::new(),
    };

    let mut world = World {
        a1: make_map(8, 8),
        a2: make_map(19, 13),
        a3: make_map(6, 8),
        a4: make_map(31, 31),
        a5: make_map(14, 13),
        a6: make_map(30, 16),
        a1npc: Vec::new(),
        a2npc: Vec::new(),
        a3npc: Vec::new(),
        a4npc: Vec::new(),
        a5npc: Vec::new(),
        a6npc: Vec::new(),
    };

    // 彩蛋入口
    if start == "@zkm" {
        emitln("开发者模式开启");
        gamekit::sleep_ms(1000);
        core.zkm = 1;
    }
    if start == "pl" {
        emit("恭喜你发现了彩蛋!\r\n1.无限体力\r\n2.拥有万能钥匙\r\n3.全都要\r\n请选则：");
        loop {
            match gamekit::read_key() {
                Some(KeyCode::Char('1')) => {
                    emit("1\r\n获得无限体力");
                    core.pl = 1;
                    break;
                }
                Some(KeyCode::Char('2')) => {
                    emit("2\r\n获得万能钥匙");
                    core.pl = 2;
                    break;
                }
                Some(KeyCode::Char('3')) => {
                    emit("3\r\n你太贪心了,一个都别想要");
                    core.pl = 3;
                    break;
                }
                _ => {}
            }
        }
        gamekit::sleep_ms(1000);
    }

    'main_menu: loop {
        ready(&mut world, &mut core);
        gamekit::hide_cursor();
        core.way = 1;
        gamekit::clear_screen();
        print_menu(core.lv);

        // 主菜单等待按键
        loop {
            match gamekit::read_key() {
                Some(KeyCode::Char('1')) => break,
                Some(KeyCode::Char('2')) => {
                    gamekit::clear_screen();
                    emit("1.简单\r\n\r\n2.正常\r\n\r\n3.困难\r\n\r\n");
                    gamekit::sleep_ms(150);
                    loop {
                        match gamekit::read_key() {
                            Some(KeyCode::Char('1')) => {
                                core.lv = 1;
                                break;
                            }
                            Some(KeyCode::Char('2')) => {
                                core.lv = 2;
                                break;
                            }
                            Some(KeyCode::Char('3')) => {
                                core.lv = 3;
                                break;
                            }
                            _ => {}
                        }
                    }
                    continue 'main_menu;
                }
                Some(KeyCode::Char('3')) => break 'main_menu,
                _ => {}
            }
        }

        // 应用彩蛋 / 开发者效果
        if core.zkm == 1 {
            core.wd += "体育办公室钥匙 宿舍门禁卡 图书馆钥匙 游泳馆钥匙 ";
            core.bli = 1001.0;
        }
        if core.pl == 1 {
            core.bli = 1001.0;
        } else if core.pl == 2 {
            core.wd += "体育办公室钥匙 宿舍门禁卡 图书馆钥匙 游泳馆钥匙 ";
        }

        // 有存档时询问是否回档
        if !core.cd.is_empty() {
            gamekit::clear_screen();
            emit("是否回档(y/n)\r\n");
            if gamekit::read_yn() == 'Y' {
                gamekit::clear_screen();
                for (i, save) in core.cd.iter().enumerate() {
                    emit(&format!("{}.{}\r\n", i + 1, save.name));
                }
                emit("请选择存档：");
                match read_save_choice(&core.cd) {
                    Some(idx) => {
                        let save = core.cd[idx].clone();
                        core.cd_o = true;
                        core.cd_x = save.x;
                        core.cd_y = save.y;
                        core.cd_a = save.a.clone();
                        core.lv = save.lv;
                        ready(&mut world, &mut core);
                        // 原版重构代码把 map1/map2 赋值放在 ready() 之前，会被 ready() 重置为 1；
                        // 这里在 ready() 之后恢复，读档才能真正回到存档所在关卡。
                        core.map1 = save.map1;
                        core.map2 = save.map2;
                        world.a1 = save.a1.clone();
                        world.a2 = save.a2.clone();
                        world.a3 = save.a3.clone();
                        world.a4 = save.a4.clone();
                        world.a5 = save.a5.clone();
                        world.a6 = save.a6.clone();
                        core.wd = save.wd.clone();
                        world.a2npc = save.a2npc.clone();
                        world.a4npc = save.a4npc.clone();
                        world.a5npc = save.a5npc.clone();
                        world.a6npc = save.a6npc.clone();
                        core.li = save.li;
                        core.bli = save.bli;
                        core.start_end = save.start_end.clone();
                        emit("\r\n读档成功");
                    }
                    None => {
                        emit("\r\n读档失败");
                    }
                }
                gamekit::sleep_ms(800);
            }
        }

        // 把 NPC 摆到地图上（a4 只在空格上放）
        for i in 0..world.a2npc.len() {
            let nx = world.a2npc[i].x as usize;
            let ny = world.a2npc[i].y as usize;
            world.a2[nx][ny] = world.a2npc[i].s.clone();
        }
        for i in 0..world.a4npc.len() {
            let nx = world.a4npc[i].x as usize;
            let ny = world.a4npc[i].y as usize;
            if world.a4[nx][ny] == "  " {
                world.a4[nx][ny] = world.a4npc[i].s.clone();
            }
        }
        for i in 0..world.a5npc.len() {
            let nx = world.a5npc[i].x as usize;
            let ny = world.a5npc[i].y as usize;
            world.a5[nx][ny] = world.a5npc[i].s.clone();
        }
        for i in 0..world.a6npc.len() {
            let nx = world.a6npc[i].x as usize;
            let ny = world.a6npc[i].y as usize;
            world.a6[nx][ny] = world.a6npc[i].s.clone();
        }

        // 关卡主循环
        let mut v18 = core.map2;
        let mut v19 = core.map1;
        loop {
            core.map3 = v18;
            core.map2 = v19;
            let mut ran = false;
            match v19 {
                1 => {
                    v19 = f1(&mut core, &mut world, v18);
                    ran = true;
                }
                2 => {
                    v19 = f2(&mut core, &mut world, v18);
                    ran = true;
                }
                3 => {
                    v19 = f3(&mut core, &mut world, v18);
                    ran = true;
                }
                4 => {
                    v19 = f4(&mut core, &mut world, v18);
                    ran = true;
                }
                _ => {}
            }
            if ran {
                core.map1 = v19;
                v18 = core.map2;
                continue;
            }
            if v19 == 5 {
                v19 = f5(&mut core, &mut world, v18);
                core.map1 = v19;
                v18 = core.map2;
                continue;
            }
            if v19 == 6 {
                v19 = f6(&mut core, &mut world, v18);
                core.map1 = v19;
                v18 = core.map2;
                continue;
            }
            if v19 == 7 || v19 == 8 {
                emit(&format!(
                    "{}{}难度游戏成功\r\n{}",
                    col(10),
                    lv_name(core.lv),
                    col(7)
                ));
                break;
            }
            if v19 == 0 {
                emitln("游戏结束");
                break;
            }
            v18 = v19;
        }

        // 是否生成“你的游戏过程.cpp”
        emit("是否生成你的游戏过程(y/n)");
        loop {
            match gamekit::read_key() {
                Some(KeyCode::Char(c)) if c.to_ascii_lowercase() == 'y' => {
                    write_replay(&core);
                    core.start_end.clear();
                    break;
                }
                Some(KeyCode::Char(c)) if c.to_ascii_lowercase() == 'n' => {
                    core.start_end.clear();
                    break;
                }
                _ => {}
            }
        }
        gamekit::show_cursor();
    }
}