// ============================================================================
//  《逃离学校》9.4（作者 zengkeman）
//  ----------------------------------------------------------------------------
//  本文件由 Hex-Rays 反编译产物（逃离学校.exe.c）手工重构而来：
//    · 去除了 CRT / STL 展开噪音，只保留完整游戏逻辑；
//    · 全部中文按语义还原为可读字符串（UTF-8 源码）；
//    · 保留原始行为：6 张地图、NPC 追逐、体力/速度系统、存档/回档、
//      难度系统、彩蛋（@zkm / pl）、通关后生成"你的游戏过程.cpp"。
//
//  编译（MSVC，源码为 UTF-8）：
//    cl /utf-8 /EHsc /std:c++17 逃离学校.cpp
//
//  运行：控制台需支持 UTF-8 中文显示（Windows 10+ 默认即可）。
// ============================================================================

#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <cstdio>
#include <cmath>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>
#include <iostream>

using std::string;
using std::vector;

// ---------------------------------------------------------------------------
// 全局游戏状态
// ---------------------------------------------------------------------------
int way = 1;              // 速度模式：1=走路  2=跑步  3=疾跑
double li = 1.0;          // 当前体力
double bli = 1.0;         // 体力上限
int lv = 1;               // 难度：1=简单 2=正常 3=困难

int map1 = 1, map2 = 1, map3 = 1;   // 关卡流转状态（map1=当前关，map2=入口关，map3=上上关）
string wd = " ";          // 已收集的道具/钥匙集合（空格分隔，find 用）

// 六张地图：格子内容为 2 字节（一个 GBK/UTF-8 中文字符 或 "  " 空格 或 "O " 出口）
string a1[8][8];    // 宿舍
string a2[19][13];  // 宿舍楼走廊
string a3[6][8];    // 楼梯间（电梯间）
string a4[31][31];  // 大校园
string a5[14][13];  // 图书馆
string a6[30][16];  // 游泳馆（体育馆）

// NPC：x=行，y=列，s=显示字符
struct NPC {
    int x, y;
    string s;
};
vector<NPC> a1npc, a2npc, a3npc, a4npc, a5npc, a6npc;

// 存档结构
struct S {
    string name;              // 存档名
    int map1, map2;           // 存档时的关卡状态
    int x, y;                 // 玩家坐标
    string a;                 // 玩家脚下格子的原内容
    int lv;                   // 难度
    string a1[8][8];   string a2[19][13];  string a3[6][8];
    string a4[31][31]; string a5[14][13];  string a6[30][16];
    string wd;                // 已收集道具
    vector<NPC> a1npc, a2npc, a3npc, a4npc, a5npc, a6npc;
    double li, bli;           // 体力
    vector<string> start_end; // 游戏过程记录
};
vector<S> CD;                 // 存档列表

// 回档标记：CD_o=1 表示读档后第一帧需要把玩家移到存档位置
bool CD_o = false;
int  CD_x = 0, CD_y = 0;
string CD_a;

// 游戏过程记录（每一帧渲染的 C++ 代码行），通关后可生成"你的游戏过程.cpp"
vector<string> start_end;

// ---------------------------------------------------------------------------
// 控制台工具
// ---------------------------------------------------------------------------
void hide() {
    HANDLE h = GetStdHandle(STD_OUTPUT_HANDLE);
    CONSOLE_CURSOR_INFO ci;
    GetConsoleCursorInfo(h, &ci);
    ci.bVisible = FALSE;
    SetConsoleCursorInfo(h, &ci);
}

void show() {
    HANDLE h = GetStdHandle(STD_OUTPUT_HANDLE);
    CONSOLE_CURSOR_INFO ci;
    GetConsoleCursorInfo(h, &ci);
    ci.bVisible = TRUE;
    SetConsoleCursorInfo(h, &ci);
}

void color(int c) {
    SetConsoleTextAttribute(GetStdHandle(STD_OUTPUT_HANDLE), (WORD)c);
}

// 速度切换：按 1/2/3 在 走路/跑步/疾跑 之间切换。
// 仅当 *s == way（当前不在运动结算间隙）时才响应，并在切换时写入游戏过程记录。
void speed(int *s) {
    if (GetAsyncKeyState('1') < 0) {
        if (*s == way && way != 1) {
            *s = 1; way = 1;
            printf("已切换为走路\n");
            start_end.push_back("\tcout<<\"已切换为走路\\n\";\n");
        }
        Sleep(150);
        return;
    }
    if (GetAsyncKeyState('2') < 0) {
        if (*s == way && way != 2) {
            *s = 2; way = 2;
            printf("已切换为跑步\n");
            start_end.push_back("\tcout<<\"已切换为跑步\\n\";\n");
        }
        Sleep(150);
        return;
    }
    if (GetAsyncKeyState('3') < 0) {
        if (*s == way && way != 3) {
            *s = 3; way = 3;
            printf("已切换为疾跑\n");
            start_end.push_back("\tcout<<\"已切换为疾跑\\n\";\n");
        }
        Sleep(150);
    }
}

// ---------------------------------------------------------------------------
// 地图初始化（等价于反编译 ready()）
// ---------------------------------------------------------------------------
void ready() {
    bli = 1.0; map2 = 1; map1 = 1; li = 1.0;
    wd = " ";

    // 游戏过程文件的头
    start_end.clear();
    start_end.push_back("#include<bits/stdc++.h>\n");
    start_end.push_back("#include<windows.h>\n");
    start_end.push_back("using namespace std;\n");
    start_end.push_back("int main(){\n");

    a1npc.clear(); a2npc.clear(); a3npc.clear();
    a4npc.clear(); a5npc.clear(); a6npc.clear();

    // ---------- 地图 a1：宿舍 8x8 ----------
    for (int i = 0; i < 8; i++)
        for (int j = 0; j < 8; j++) a1[i][j] = "  ";
    for (int c = 1; c <= 7; c++) { a1[1][c] = "墙"; a1[7][c] = "墙"; }          // 上下墙
    for (int r = 2; r <= 5; r++) {                                              // 左右墙 + 床
        a1[r][1] = "墙"; a1[r][7] = "墙";
        a1[r][2] = "床"; a1[r][6] = "床";
    }
    a1[6][1] = "墙"; a1[6][7] = "墙"; a1[6][2] = "柜"; a1[6][6] = "柜";
    a1[7][4] = "门";                                                           // 出口门

    // ---------- 地图 a2：宿舍楼走廊 19x13 ----------
    for (int i = 0; i < 19; i++)
        for (int j = 0; j < 13; j++) a2[i][j] = "  ";
    for (int c = 3; c <= 9; c++) { a2[1][c] = "墙"; a2[18][c] = "墙"; }         // 上下墙
    a2[1][8] = "柜";
    {   // 原版 for(ii=2; ii<=9; ++ii)：ii==6 时先赋 6 再置 ii=9 继续赋 9（跳过 7、8）
        int r = 2;
        while (r <= 9) {
            a2[r][3] = "墙"; a2[r][9] = "墙";
            if (r == 6) r = 9;
            else r++;
        }
    }
    a2[6][1] = "墙"; a2[6][2] = "墙";
    a2[7][9] = "墙"; a2[7][1] = "墙";
    a2[8][9] = "墙"; a2[8][1] = "墙";
    a2[7][1] = "柜";                                                           // 宿舍门禁卡位置（后被物品覆盖）
    a2[8][8] = "消";
    a2[9][12] = "墙"; a2[9][11] = "墙"; a2[9][10] = "墙"; a2[9][1] = "墙"; a2[9][2] = "墙";
    for (int r = 10; r <= 13; r++) {
        a2[r][12] = "墙"; a2[r][3] = "墙";
        if (r > 11) a2[r][9] = "墙";
    }
    a2[12][10] = "墙"; a2[13][10] = "墙";                                       // 电闸两侧墙体
    a2[12][11] = "O "; a2[13][11] = "电";                                       // 通往楼梯间出口 / 电闸
    for (int r = 14; r <= 17; r++) { a2[r][9] = "墙"; a2[r][3] = "墙"; }
    a2[16][9] = "O ";                                                          // 回宿舍出口
    a2[15][8] = "墙"; a2[9][4] = "墙"; a2[7][3] = "墙";

    // ---------- 地图 a3：楼梯间 6x8 ----------
    for (int i = 0; i < 6; i++)
        for (int j = 0; j < 8; j++) a3[i][j] = "  ";
    for (int c = 1; c <= 6; c++) { a3[5][c] = "墙"; a3[1][c] = "墙"; }
    for (int r = 2; r <= 4; r++) { a3[r][7] = "墙"; a3[r][6] = "墙"; a3[r][1] = "墙"; }
    a3[3][1] = "门";                                                           // 需要宿舍门禁卡
    a3[3][6] = "O ";                                                           // 回走廊出口
    a3[3][7] = "电";

    // ---------- 地图 a4：大校园 31x31 ----------
    for (int i = 0; i < 31; i++)
        for (int j = 0; j < 31; j++) a4[i][j] = "  ";
    for (int c = 1; c <= 30; c++) { a4[30][c] = "墙"; a4[1][c] = "墙"; }        // 上下墙
    for (int r = 2; r <= 30; r++) { a4[r][30] = "墙"; a4[r][1] = "墙"; }        // 左右墙
    a4[14][30] = "大"; a4[1][14] = "大";                                       // 学校大门（大字）
    a4[15][30] = "门"; a4[1][15] = "门";

    // 教学楼区域（行4~12 列5~11 的矩形房间）
    for (int c = 5; c <= 10; c++) { a4[12][c] = "墙"; a4[4][c] = "墙"; }
    for (int r = 5; r <= 12; r++) { a4[r][10] = "墙"; a4[r][5] = "墙"; }
    a4[12][8] = "  "; a4[12][8] = "O ";                                        // 教学楼出口（回宿舍楼）
    a4[7][7] = "教"; a4[8][7] = "学"; a4[9][7] = "楼";

    // 食堂区域（行4~11 列19~24）
    for (int c = 19; c <= 23; c++) { a4[11][c] = "墙"; a4[4][c] = "墙"; }
    for (int r = 5; r <= 11; r++) { a4[r][23] = "墙"; a4[r][19] = "墙"; }
    a4[10][19] = "门";
    a4[7][21] = "食"; a4[8][21] = "堂";

    // 宿舍楼区域（行5~11 列13~26）
    a4[6][16] = "墙"; a4[6][13] = "墙";
    a4[11][16] = "墙"; a4[11][13] = "墙";
    for (int c = 24; c <= 26; c++) { a4[11][c] = "墙"; a4[5][c] = "墙"; }
    for (int r = 6; r <= 11; r++) a4[r][26] = "墙";
    a4[6][24] = "女";
    a4[19][24] = "男"; a4[20][24] = "生"; a4[7][24] = "生";
    a4[21][24] = "宿"; a4[8][24] = "宿";
    a4[22][24] = "舍"; a4[9][24] = "舍";
    a4[9][26] = "O ";                                                          // 宿舍出口（通楼梯间）

    // 图书馆区域（行17~29 列2~16）
    for (int c = 2; c <= 6; c++) { a4[24][c] = "墙"; a4[17][c] = "墙"; }
    for (int r = 18; r <= 29; r++) a4[r][6] = "墙";
    a4[19][3] = "图"; a4[20][3] = "书"; a4[21][3] = "馆";
    a4[17][5] = "门";                                                          // 图书馆门（需图书馆钥匙）

    // 明礼堂区域（行16~23 列10~16）
    for (int c = 10; c <= 16; c++) { a4[23][c] = "墙"; a4[16][c] = "墙"; }
    for (int r = 17; r <= 23; r++) { a4[r][16] = "墙"; a4[r][10] = "墙"; }
    a4[18][13] = "明"; a4[19][13] = "礼"; a4[20][13] = "堂";
    a4[23][15] = "门"; a4[16][15] = "门";

    // 体育馆区域（行18~28 列20~26）
    a4[25][3] = "墙"; a4[26][3] = "墙";
    a4[28][2] = "墙"; a4[28][3] = "墙"; a4[28][4] = "墙";
    for (int c = 20; c <= 26; c++) { a4[28][c] = "墙"; a4[18][c] = "墙"; }
    for (int r = 19; r <= 28; r++) { a4[r][26] = "墙"; a4[r][20] = "墙"; }
    for (int r = 19; r <= 24; r++) a4[r][23] = "墙";
    a4[24][23] = "墙"; a4[24][24] = "墙"; a4[24][25] = "墙";
    a4[23][22] = "游"; a4[24][22] = "泳"; a4[25][22] = "馆";
    a4[22][26] = "O ";                                                          // 体育办公室出口（通游泳馆）
    a4[24][14] = "墙";                                                          // 体育办公室上方隔墙

    // 体育办公室区域（行25~28 列10~16）
    for (int c = 10; c <= 16; c++) { a4[28][c] = "墙"; a4[25][c] = "墙"; }
    a4[26][16] = "墙"; a4[26][10] = "墙";
    a4[27][16] = "墙"; a4[27][10] = "墙";
    a4[26][26] = "门";                                                          // 游泳馆后门（需游泳馆钥匙）
    a4[19][20] = "门";                                                          // 游泳馆前门（需游泳馆钥匙）
    a4[26][2] = "O ";                                                           // 图书馆通往体育馆的出口
    a4[26][11] = "体"; a4[26][12] = "育"; a4[26][13] = "办";
    a4[26][14] = "公"; a4[26][15] = "室";
    a4[25][13] = "门";                                                          // 体育办公室门（需体育办公室钥匙）
    a4[13][30] = "亭"; a4[1][13] = "亭";                                        // 亭子

    // ---------- 地图 a5：图书馆 14x13 ----------
    for (int i = 0; i < 14; i++)
        for (int j = 0; j < 13; j++) a5[i][j] = "  ";
    for (int c = 1; c <= 12; c++) { a5[13][c] = "墙"; a5[1][c] = "墙"; }
    for (int r = 2; r <= 13; r++) { a5[r][12] = "墙"; a5[r][1] = "墙"; }
    a5[1][11] = "  ";                                                           // 先破墙……
    for (int c = 4; c <= 10; c += 2) { a5[3][c] = "墙"; a5[2][c] = "墙"; }
    for (int c = 3; c <= 9; c += 2)
        for (int r = 5; r <= 10; r++) a5[r][c] = "墙";
    for (int c = 3; c <= 10; c++) a5[7][c] = "墙";
    for (int c = 4; c <= 10; c += 2) { a5[12][c] = "墙"; a5[11][c] = "墙"; }
    a5[13][11] = "柜"; a5[13][2] = "柜";
    a5[11][2] = "墙";
    a5[1][11] = "O ";                                                           // ……再放出口（回校园）

    // ---------- 地图 a6：游泳馆（体育馆）30x16 ----------
    for (int i = 0; i < 30; i++)
        for (int j = 0; j < 16; j++) a6[i][j] = "  ";
    for (int c = 1; c <= 15; c++) { a6[29][c] = "墙"; a6[1][c] = "墙"; }
    for (int r = 2; r <= 29; r++) {
        a6[r][1] = "墙";
        if (r > 23) a6[r][15] = "墙";
    }
    a6[2][2] = "书"; a6[2][3] = "书"; a6[2][4] = "书";
    for (int r = 2; r <= 4; r++) { a6[r][10] = "书"; a6[r][7] = "书"; a6[r][5] = "书"; }
    for (int c = 4; c <= 7; c++) { a6[9][c] = "墙"; a6[6][c] = "墙"; }
    a6[7][7] = "墙"; a6[7][4] = "墙";
    a6[2][11] = "墙"; a6[2][6] = "墙";
    a6[3][11] = "墙"; a6[3][6] = "墙";
    for (int c = 11; c <= 14; c++) a6[10][c] = "墙";
    for (int kk = 9; kk <= 23; kk++) {
        a6[kk][9] = "墙";
        if (kk > 11) a6[kk][((kk - 12) >> 1) + 9] = "墙";
    }
    a6[10][10] = "门";                                                          // 游泳馆门
    for (int r = 9; r <= 21; r++) a6[r][4] = "墙";
    for (int r = 9; r <= 16; r++) a6[r][7] = "墙";
    for (int c = 6; c <= 8; c++) {
        a6[20][c] = "墙"; a6[18][c] = "墙"; a6[17][c] = "墙"; a6[15][c] = "墙";
    }
    a6[16][8] = "墙";
    a6[18][9] = "墙"; a6[19][9] = "墙"; a6[20][9] = "墙";
    a6[13][5] = "墙"; a6[11][6] = "墙";
    a6[29][9] = "柜"; a6[10][6] = "柜";
    a6[22][11] = "墙"; a6[21][11] = "墙"; a6[21][10] = "墙"; a6[20][10] = "墙";
    for (int c = 4; c <= 10; c++) a6[24][c] = "墙";
    for (int r = 25; r <= 29; r++) { a6[r][10] = "墙"; a6[r][4] = "墙"; }
    a6[25][4] = "O ";                                                           // 出口（回校园）
    a6[1][13] = "O ";                                                           // 出口（游泳馆后门）
    for (int r = 24; r <= 29; r++) a6[r][14] = "书";
    a6[27][12] = "桌"; a6[26][12] = "桌";
    a6[26][6] = "桌"; a6[26][7] = "桌"; a6[26][8] = "桌";
    a6[27][6] = "桌"; a6[27][7] = "桌"; a6[27][8] = "桌";

    // ---------- 按难度放置 NPC ----------
    // a2（走廊）：宿管
    if (lv == 1) {
        a2npc.push_back({9, 8, "宿"});
    } else if (lv == 2) {
        a2npc.push_back({2, 4, "宿"});
        a2npc.push_back({9, 8, "宿"});
    } else {
        a2npc.push_back({7, 2, "宿"});
        a2npc.push_back({9, 8, "宿"});
        a2npc.push_back({2, 8, "宿"});
    }
    // a4（校园）：保安/老师/校长
    if (lv == 1) {
        a4npc.push_back({1, 13, "保"}); a4npc.push_back({13, 30, "保"});
        a4npc.push_back({8, 13, "师"}); a4npc.push_back({10, 28, "师"});
        a4npc.push_back({20, 8, "师"}); a4npc.push_back({29, 23, "师"});
        a4npc.push_back({12, 16, "师"}); a4npc.push_back({1, 14, "校"});
    } else if (lv == 2) {
        a4npc.push_back({1, 13, "保"}); a4npc.push_back({13, 30, "保"});
        a4npc.push_back({20, 8, "师"}); a4npc.push_back({10, 28, "师"});
        a4npc.push_back({5, 12, "师"}); a4npc.push_back({14, 19, "师"});
        a4npc.push_back({29, 23, "师"}); a4npc.push_back({12, 3, "师"});
        a4npc.push_back({1, 14, "校"});
    } else {
        a4npc.push_back({1, 13, "保"}); a4npc.push_back({13, 30, "保"});
        a4npc.push_back({5, 12, "师"}); a4npc.push_back({8, 17, "师"});
        a4npc.push_back({10, 28, "师"}); a4npc.push_back({14, 19, "师"});
        a4npc.push_back({23, 8, "师"}); a4npc.push_back({28, 19, "师"});
        a4npc.push_back({12, 3, "师"}); a4npc.push_back({1, 14, "校"});
    }
    // a5（图书馆）：老师
    if (lv == 1) {
        a5npc.push_back({12, 11, "师"});
    } else if (lv == 2) {
        a5npc.push_back({12, 3, "师"});
    } else {
        a5npc.push_back({4, 2, "师"});
        a5npc.push_back({12, 2, "师"});
    }
    // a6（游泳馆）：保安/老师
    if (lv == 1) {
        a6npc.push_back({28, 9, "保"});
        a6npc.push_back({8, 6, "师"}); a6npc.push_back({16, 7, "师"});
    } else if (lv == 2) {
        a6npc.push_back({28, 9, "保"});
        a6npc.push_back({8, 6, "师"}); a6npc.push_back({16, 7, "师"});
        a6npc.push_back({24, 11, "师"});
    } else {
        a6npc.push_back({28, 9, "保"});
        a6npc.push_back({8, 6, "师"}); a6npc.push_back({16, 7, "师"});
        a6npc.push_back({19, 7, "师"}); a6npc.push_back({24, 11, "师"});
    }
}

// 前向声明：渲染函数（move 的读档定位分支需要调用）
template <int H, int W> void coutt(string (&a0)[H][W], int x, int y, int bu);

// ---------------------------------------------------------------------------
// 玩家移动（模板：H 行、W 列）
//   a0   地图
//   x,y  玩家坐标（行,列）
//   an   输出：本帧是否移动过
//   bu   步数计数器（每走一步 -1，用于体力结算节奏）
//   a    玩家脚下格子的原内容（移动后用于还原）
// ---------------------------------------------------------------------------
template <int H, int W>
void move(string (&a0)[H][W], int *x, int *y, int *an, int *bu, string *a) {
    int g = map1;

    // 读档后第一帧：把玩家放到存档位置
    if (CD_o) {
        *x = CD_x; *y = CD_y;
        *a = CD_a;
        CD_o = false;
        coutt(a0, *x, *y, *bu);   // 注：coutt 声明在下方，模板见后
        return;
    }

    // W 上
    if (GetAsyncKeyState('W') < 0) {
        if (a0[*x - 1][*y] != "  " && a0[*x - 1][*y] != "O ")
            return;                                   // 上方向只允许空格和出口
        a0[*x][*y] = *a;                              // 还原原格
        *x = *x - 1;
        *a = a0[*x][*y];                              // 记录新格原内容
        a0[*x][*y] = "我";                            // 放置玩家
        *an = 1; --*bu; Sleep(150);
        return;
    }
    // S 下
    if (GetAsyncKeyState('S') < 0) {
        if (a0[*x + 1][*y] != "  " && a0[*x + 1][*y] != "O ")
            return;
        a0[*x][*y] = *a;
        *x = *x + 1;
        *a = a0[*x][*y];
        a0[*x][*y] = "我";
        *an = 1; --*bu; Sleep(150);
        return;
    }
    // A 左（额外允许"床"，便于在宿舍里上下床）
    if (GetAsyncKeyState('A') < 0) {
        if (a0[*x][*y - 1] != "  " && a0[*x][*y - 1] != "O " && a0[*x][*y - 1] != "床")
            return;
        a0[*x][*y] = *a;
        *y = *y - 1;
        *a = a0[*x][*y];
        a0[*x][*y] = "我";
        *an = 1; --*bu; Sleep(150);
        return;
    }
    // D 右（同上）
    if (GetAsyncKeyState('D') < 0) {
        if (a0[*x][*y + 1] != "  " && a0[*x][*y + 1] != "O " && a0[*x][*y + 1] != "床")
            return;
        a0[*x][*y] = *a;
        *y = *y + 1;
        *a = a0[*x][*y];
        a0[*x][*y] = "我";
        *an = 1; --*bu; Sleep(150);
        return;
    }
    // Q 存档
    if (GetAsyncKeyState('Q') < 0) {
        // 规则：当前关等于入口关，或正在运动中（步数计数器与速度不一致）时不能存档
        if (g == map3 || *bu != way) {
            MessageBoxW(0, L"无法存档", L"提示", 0);   // 宽字符弹窗，避免 UTF-8→ANSI 乱码
            return;
        }
        printf("\x1B[2J\x1B[H");
        printf("请输入存档名字:");
        string name;
        Sleep(150);
        for (;;) {
            if (GetAsyncKeyState(VK_RETURN) < 0) break;      // 回车结束
            Sleep(10);
            // 字母 a-z，Shift 变大写
            for (int v = 'a'; v <= 'z'; v++) {
                if (GetAsyncKeyState(v - 32) < 0 && GetAsyncKeyState(VK_SHIFT) < 0) { // 大写
                    printf("%c", v - 32); name += (char)(v - 32); Sleep(150); goto input_done;
                }
                if (GetAsyncKeyState(v) < 0) {              // 小写
                    printf("%c", v); name += (char)v; Sleep(150); goto input_done;
                }
            }
            // 数字 0-9
            for (int v = '0'; v <= '9'; v++) {
                if (GetAsyncKeyState(v) < 0) {
                    printf("%c", v); name += (char)v; Sleep(150); goto input_done;
                }
            }
            // 退格
            if (GetAsyncKeyState(VK_BACK) < 0 && !name.empty()) {
                printf("\x1B[2J\x1B[H");
                name.erase(name.size() - 1);
                printf("请输入存档名字:%s", name.c_str());
                Sleep(150);
            }
        input_done:;
        }
        // 打包存档
        S s;
        s.name = name;
        s.map1 = g;
        s.map2 = map3;
        s.x = *x; s.y = *y;
        s.a = *a;
        s.lv = lv;
        for (int i = 0; i < 8;  i++) for (int j = 0; j < 8;  j++) s.a1[i][j] = a1[i][j];
        for (int i = 0; i < 19; i++) for (int j = 0; j < 13; j++) s.a2[i][j] = a2[i][j];
        for (int i = 0; i < 6;  i++) for (int j = 0; j < 8;  j++) s.a3[i][j] = a3[i][j];
        for (int i = 0; i < 31; i++) for (int j = 0; j < 31; j++) s.a4[i][j] = a4[i][j];
        for (int i = 0; i < 14; i++) for (int j = 0; j < 13; j++) s.a5[i][j] = a5[i][j];
        for (int i = 0; i < 30; i++) for (int j = 0; j < 16; j++) s.a6[i][j] = a6[i][j];
        s.wd = wd;
        s.a1npc = a1npc; s.a2npc = a2npc; s.a3npc = a3npc;
        s.a4npc = a4npc; s.a5npc = a5npc; s.a6npc = a6npc;
        s.li = li; s.bli = bli;
        s.start_end = start_end;
        CD.push_back(s);
        printf("\n存档成功");
        Sleep(800);
        coutt(a0, *x, *y, *bu);
    }
}

// ---------------------------------------------------------------------------
// 渲染一帧（模板：H 行、W 列）
//   显示体力、当前速度、以玩家为中心的 7x7 视野地图，并把本帧渲染代码
//   写入 start_end（供通关后生成"你的游戏过程.cpp"）。
// ---------------------------------------------------------------------------
template <int H, int W>
void coutt(string (&a0)[H][W], int x, int y, int bu) {
    if (CD_o) return;                    // 读档定位帧不渲染

    printf("\x1B[2J\x1B[H");             // 清屏
    start_end.push_back("\tSleep(300);\n");
    start_end.push_back("\tsystem(\"cls\");\n");

    // ---- 体力行 ----
    if (bli <= 1000.0) {
        color(14);                       // 黄色"体力"
        printf("体力：");
        if (li < 1.0) color(12);         // 体力不足 1 变红
        printf("%.1lf", li);
        color(14);
        printf("/%.1lf\n", bli);
        color(7);
        char buf[64];
        snprintf(buf, sizeof buf, "\tcout<<\"体力：%.1lf/%.1lf\\n\";\n", li, bli);
        start_end.push_back(buf);
    } else {
        // 无限体力（彩蛋/开发者模式）：显示 ∞/∞，体力始终回满
        color(14);
        printf("体力：∞/∞\n");
        color(7);
        start_end.push_back("\tcout<<\"体力：∞/∞\\n\";\n");
        li = bli;
    }

    // ---- 速度行 ----
    color(14);
    printf("当前速度:");
    if (way == 1) { color(2); printf("走路"); }
    else if (way == 2) { color(6); printf("跑步"); }
    else { color(4); printf("疾跑"); }
    color(14);
    if (bu != way) printf("(运动中)");
    printf("\n");
    color(7);

    // ---- 地图视野：以玩家为中心 7x7，边界裁剪到地图内部 ----
    int colL = (y - 3 > 0) ? y - 3 : 1;              // 列范围 [colL, colR]
    int colR = (y + 3 < W - 1) ? y + 3 : W - 1;
    int rowL = (x - 3 > 0) ? x - 3 : 1;              // 行范围 [rowL, rowR]
    int rowR = (x + 3 < H - 1) ? x + 3 : H - 1;

    string s = "\tcout<<\"";
    // 顶边框
    printf("+"); s += "+";
    for (int c = colL; c <= colR; c++) { printf("--"); s += "--"; }
    printf("+\n"); s += "+\\n";
    // 内容行
    for (int r = rowL; r <= rowR; r++) {
        printf("|"); s += "|";
        for (int c = colL; c <= colR; c++) {
            const string &cell = a0[r][c];
            if (cell != "  ") {
                // 校园里：亭子蓝色，其余建筑灰色
                if (map1 == 4) {
                    if (cell == "亭") color(1);
                    else color(8);
                }
                if (cell == "书") color(8);          // 书/无 = 灰
                if (cell == "墙") color(15);         // 墙 = 白
                if (cell == "我") color(12);         // 玩家 = 亮红
                if ((cell == "宿" && map1 != 4) || cell == "师" || cell == "保")
                    color(4);                        // 宿管/老师/保安 = 红
                if (cell == "无") color(8);
                if (cell == "柜" || cell == "桌") color(6);   // 柜/桌 = 棕
                if (cell == "大" || cell == "门" || cell == "O ")
                    color(10);                       // 大门/门/出口 = 绿
                if (map1 == 1 && cell == "床") color(9);      // 宿舍的床 = 蓝
                if (map1 <= 3 && cell == "电") color(8);      // 电闸 = 灰
                printf("%s", cell.c_str());
                s += cell;
                color(7);
            } else {
                printf("%s", cell.c_str());
                s += cell;
            }
        }
        printf("|\n"); s += "|\\n";
    }
    // 底边框
    printf("+"); s += "+";
    for (int c = colL; c <= colR; c++) { printf("--"); s += "--"; }
    printf("+\n"); s += "+\\n";

    s += "\\n\";\n";
    start_end.push_back(s);
}

// ---------------------------------------------------------------------------
// NPC 移动（模板：H 行、W 列）。返回 true 表示玩家被抓住。
//   追逐规则：
//     · 校长"校"：持有" 大门钥匙 "时才追（游戏中无此道具，故从不追）
//     · 保安"保"：曼哈顿距离 <=6 时追 2 步，每步 -0.05 体力
//     · 老师"师"、宿管"宿"：距离 <=4 时追 1 步，每步 -0.1 体力
//   移动优先拉长轴，目标格必须是空格"  "；移动前清掉自己的原格。
// ---------------------------------------------------------------------------
template <int H, int W>
bool npcmove(vector<NPC> &a0npc, string (&a0)[H][W], int x, int y) {
    for (size_t i = 0; i < a0npc.size(); i++) {
        NPC &n = a0npc[i];

        // ---- 校长：仅当持有" 大门钥匙 "时追逐 ----
        if (n.s == "校") {
            if (wd.find(" 大门钥匙 ") == string::npos) continue;
            for (int step = 0; step < 2; step++) {
                int dx = n.x - x, dy = n.y - y;
                // 尝试水平移动
                if (abs(dx) >= abs(dy)) {
                    int d = (x == n.x) ? 1 : abs(dx);
                    if (a0[n.x - dx / d][n.y] == "  ") {
                        if (n.x != x) {
                            if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";   // 清原格
                            n.x = n.x - dx / abs(dx);
                            a0[n.x][n.y] = n.s;
                            li -= 0.05;
                            continue;
                        }
                        dy = n.y - y;
                    } else {
                        dy = n.y - y;
                    }
                }
                // 尝试垂直移动
                int d = (y == n.y) ? 1 : abs(dy);
                if (a0[n.x][n.y - dy / d] == "  " && n.y != y) {
                    if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";
                    n.y = n.y - dy / abs(dy);
                    a0[n.x][n.y] = n.s;
                    li -= 0.05;
                } else {
                    // 垂直不通则再试水平
                    int d2 = (x == n.x) ? 1 : abs(dx);
                    if (a0[n.x - dx / d2][n.y] == "  ") {
                        if (n.x == x) continue;
                        if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";
                        n.x = n.x - dx / abs(dx);
                        a0[n.x][n.y] = n.s;
                        li -= 0.05;
                    }
                }
            }
            if (abs(n.x - x) <= 1 && abs(n.y - y) <= 1) return true;   // 抓住
            continue;
        }

        // ---- 保安：距离 <=6 追 2 步 ----
        if (n.s == "保") {
            if (abs(n.x - x) + abs(n.y - y) > 6) continue;
            for (int step = 0; step < 2; step++) {
                int dx = n.x - x, dy = n.y - y;
                if (abs(dx) >= abs(dy)) {
                    int d = (x == n.x) ? 1 : abs(dx);
                    if (a0[n.x - dx / d][n.y] == "  ") {
                        if (n.x != x) {
                            if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";
                            n.x = n.x - dx / abs(dx);
                            a0[n.x][n.y] = n.s;
                            li -= 0.05;
                            continue;
                        }
                        dy = n.y - y;
                    } else {
                        dy = n.y - y;
                    }
                }
                int d = (y == n.y) ? 1 : abs(dy);
                if (a0[n.x][n.y - dy / d] == "  " && n.y != y) {
                    if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";
                    n.y = n.y - dy / abs(dy);
                    a0[n.x][n.y] = n.s;
                    li -= 0.05;
                } else {
                    int d2 = (x == n.x) ? 1 : abs(dx);
                    if (a0[n.x - dx / d2][n.y] == "  ") {
                        if (n.x == x) continue;
                        if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";
                        n.x = n.x - dx / abs(dx);
                        a0[n.x][n.y] = n.s;
                        li -= 0.05;
                    }
                }
            }
            if (abs(n.x - x) <= 1 && abs(n.y - y) <= 1) return true;
            continue;
        }

        // ---- 老师 / 宿管：距离 <=4 追 1 步 ----
        int dx = n.x - x, dy = n.y - y;
        if (abs(dx) + abs(dy) > 4) continue;
        if (abs(dx) < abs(dy)) goto do_vertical;               // 垂直优先
        // 水平
        {
            int d = (x == n.x) ? 1 : abs(dx);
            if (a0[n.x - dx / d][n.y] == "  ") {
                if (n.x != x) {
                    if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";
                    n.x = n.x - dx / abs(dx);
                    a0[n.x][n.y] = n.s;
                    li -= 0.1;
                    goto check;
                }
                dy = n.y - y;
            } else {
                dy = n.y - y;
            }
        }
    do_vertical:
        {
            int d = (y == n.y) ? 1 : abs(dy);
            if (a0[n.x][n.y - dy / d] == "  " && n.y != y) {
                if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";
                n.y = n.y - dy / abs(dy);
                a0[n.x][n.y] = n.s;
                li -= 0.1;
            } else {
                int d2 = (x == n.x) ? 1 : abs(dx);
                if (a0[n.x - dx / d2][n.y] == "  ") {
                    if (n.x == x) goto check;
                    if (a0[n.x][n.y] == n.s) a0[n.x][n.y] = "  ";
                    n.x = n.x - dx / abs(dx);
                    a0[n.x][n.y] = n.s;
                    li -= 0.1;
                }
            }
        }
    check:
        if (abs(n.x - x) <= 1 && abs(n.y - y) <= 1) return true;
    }
    return false;
}

// ---------------------------------------------------------------------------
// 关卡 1：宿舍（8x8）
//   入口 o==1：出生在床上 (4,6)；o==2：从走廊回来，出生在 (6,4)
//   简单难度：门直接打开；否则 150 帧内必须回到床上，
//   宿管会来查房，查完门才开。
//   走到 (7,4) 返回 2（去走廊）。
// ---------------------------------------------------------------------------
int f1(int o) {
    Sleep(500);
    way = 1;
    int c = 1;         // 步数计数器（本关不参与体力结算）
    int x, y, an = 0;
    string a;
    if (o == 1) {
        x = 4; y = 6; a1[4][6] = "我"; a = "床";
    } else if (o == 2) {
        x = 6; y = 4; a1[6][4] = "我"; a = "  ";
    }

    if (lv == 1) {
        a1[7][4] = "O ";                 // 简单：门直接开
    } else {
        // 困难/正常：150 帧倒计时回床
        an = 0;
        coutt(a1, x, y, c);
        int v6 = 150;
        do {
            if (GetAsyncKeyState(VK_ESCAPE) < 0) return 0;
            move(a1, &x, &y, &an, &c, &a);
            if (an) {
                c = 1;
                li = fmin(bli, li + 0.1);            // 走路回体力
                coutt(a1, x, y, 1);
                an = 0;
                if (x == 6 && (y == 3 || y == 5)) { // 捡饮料
                    a = "无";
                    printf("获得1瓶饮料,体力上限+1");
                    bli = bli + 1.0; li = li + 1.0;
                }
            }
            Sleep(30);
            --v6;
        } while (v6);

        // 时间到：宿管堵门
        a1[7][4] = "宿";
        coutt(a1, x, y, c);
        if (x == 4 && y == 6) {
            // 玩家已上床：宿管查房动画（来回走动），查完开门
            Sleep(500);
            a1[7][4] = "O "; a1[6][4] = "宿";
            coutt(a1, x, y, c); Sleep(500);
            a1[6][4] = "  "; a1[6][3] = "宿";
            coutt(a1, x, y, c);
            printf("宿检查中..."); Sleep(1000);
            a1[6][3] = "无"; a1[6][4] = "宿";
            coutt(a1, x, y, c); Sleep(500);
            a1[6][4] = "  "; a1[6][5] = "宿";
            coutt(a1, x, y, c);
            printf("宿检查中..."); Sleep(1000);
            a1[6][5] = "无"; a1[6][4] = "宿";
            coutt(a1, x, y, c); Sleep(500);
            a1[6][4] = "  "; a1[7][4] = "宿";
            coutt(a1, x, y, c); Sleep(500);
            // 查房结束，门开
            a1[7][4] = "O ";
        } else {
            printf("你被宿发现没有上自己的床了\n");
            return 0;
        }
    }

    // 主循环
    an = 0;
    coutt(a1, x, y, c);
    for (;;) {
        if (GetAsyncKeyState(VK_ESCAPE) < 0) return 0;
        move(a1, &x, &y, &an, &c, &a);
        if (an) {
            c = 1;
            li = fmin(bli, li + 0.1);
            coutt(a1, x, y, 1);
            an = 0;
            if (x == 6 && (y == 3 || y == 5)) {
                a = "无";
                printf("获得1瓶饮料,体力上限+1");
                bli = bli + 1.0; li = li + 1.0;
            }
        }
        if (x == 7 && y == 4) {                      // 出门
            coutt(a1, 7, 4, c);
            a1[x][y] = "O ";
            return 2;
        }
        Sleep(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 2：宿舍楼走廊（19x13）
//   入口 o==1：从宿舍来 (16,8)；o==3：从楼梯间来 (11,11)
//   道具：(7,2) 宿舍门禁卡；(2,8) 体育办公室钥匙
//   出口：O(16,9) 回宿舍；O(12,11) 去楼梯间
// ---------------------------------------------------------------------------
int f2(int o) {
    Sleep(500);
    int x, y, an = 0, c;
    string a = "  ";
    if (o == 1) { x = 16; y = 8; a2[16][8] = "我"; }
    else if (o == 3) { x = 11; y = 11; a2[11][11] = "我"; }
    an = 0; c = way;
    coutt(a2, x, y, way);

    for (;;) {
        if (an) {
            int v2 = c;
            if (c) {
                // 结算节奏未到：检查当前体力
                if (li <= 0.0) {
                    coutt(a2, x, y, v2);
                    printf("你体力不足\n");
                    return 0;
                }
            } else {
                // 每 way 步结算一次：NPC 移动 + 体力结算
                if (npcmove(a2npc, a2, x, y)) {
                    coutt(a2, x, y, c);
                    return 0;                        // 被抓
                }
                v2 = way;
                if (way == 1) {
                    li = fmin(bli, li + 0.1);        // 走路回体力
                } else {
                    li = fmax(0.0, li - (way == 2 ? 0.5 : 1.0));   // 跑步/疾跑消耗
                }
                c = way;
                if (li <= 0.0) {
                    coutt(a2, x, y, v2);
                    printf("你体力不足\n");
                    return 0;
                }
            }
            coutt(a2, x, y, v2);
            an = 0;
            if (y == 2 && x == 7) {                  // 宿舍门禁卡
                wd += "宿舍门禁卡 ";
                a = "无";
                printf("获得宿舍门禁卡\n");
            }
            if (y == 8 && x == 2) {                  // 体育办公室钥匙
                wd += "体育办公室钥匙 ";
                a = "无";
                printf("获得体育办公室钥匙\n");
            }
        }
        if (GetAsyncKeyState(VK_ESCAPE) < 0) return 0;
        move(a2, &x, &y, &an, &c, &a);
        speed(&c);
        if (x == 16) {
            if (y == 9) {                            // 回宿舍
                coutt(a2, 16, 9, c);
                a2[x][y] = "O ";
                return 1;
            }
        } else if (x == 12 && y == 11) {             // 去楼梯间
            coutt(a2, 12, 11, c);
            a2[x][y] = "O ";
            return 3;
        }
        Sleep(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 3：楼梯间（6x8）
//   入口 o==2：从走廊来 (3,5)；o==4：从校园来 (3,2)
//   (3,1) 是门，持有" 宿舍门禁卡 "才打开
//   出口：O(3,6) 回走廊；O(3,1) 去校园
// ---------------------------------------------------------------------------
int f3(int o) {
    Sleep(500);
    way = 1;
    int x, y, an = 0, c = 1;
    string a = "  ";
    if (o == 2) { x = 3; y = 5; a3[3][5] = "我"; }
    else if (o == 4) { x = 3; y = 2; a3[3][2] = "我"; }
    an = 0; c = 1;
    coutt(a3, x, y, 1);

    for (;;) {
        if (an) {
            c = 1;
            if (y == 2 && x == 3) {
                // 站在门边：有门禁卡则开门
                if (a3[3][1] != "O " && wd.find(" 宿舍门禁卡 ") != string::npos) {
                    a3[3][1] = "O ";
                }
                li = fmin(bli, li + 0.1);
                coutt(a3, x, y, c);
                if (a3[3][1] != "O ") printf("需要宿舍门禁卡\n");
            } else {
                li = fmin(bli, li + 0.1);
                coutt(a3, x, y, 1);
            }
            an = 0;
        }
        if (GetAsyncKeyState(VK_ESCAPE) < 0) return 0;
        move(a3, &x, &y, &an, &c, &a);
        if (x == 3) {
            if (y == 6) {                            // 回走廊
                coutt(a3, 3, 6, c);
                a3[x][y] = "O ";
                return 2;
            }
            if (y == 1) {                            // 去校园
                coutt(a3, 3, 1, c);
                a3[x][y] = "O ";
                return 4;
            }
        }
        Sleep(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 4：大校园（31x31）
//   入口 o==3：从楼梯间来 (22,27)；o==5：从图书馆来 (24,13)；o==6：从游泳馆来 (16,5)
//   四扇钥匙门：
//     (24,13) 体育办公室门 -> 需" 体育办公室钥匙 "
//     (16,5)  图书馆门      -> 需" 图书馆钥匙 "
//     (19,19) 游泳馆前门    -> 需" 游泳馆钥匙 "
//     (26,27) 游泳馆后门    -> 需" 游泳馆钥匙 "
//   出口：
//     (22,26) -> 3 回楼梯间
//     (25,13) -> 5 去图书馆
//     (17,5)  -> 6 去游泳馆
//     (19,20) -> 7 通关！（游泳馆前门）
//     (26,26) -> 8 通关！（游泳馆后门）
// ---------------------------------------------------------------------------
int f4(int o) {
    Sleep(500);
    int x, y, an = 0, c;
    string a = "  ";
    switch (o) {
        case 3: x = 22; y = 27; a4[22][27] = "我"; break;
        case 5: x = 24; y = 13; a4[24][13] = "我"; break;
        case 6: x = 16; y = 5;  a4[16][5]  = "我"; break;
    }
    an = 0; c = way;
    coutt(a4, x, y, way);

    for (;;) {
        if (an) {
            if (c) {
                if (li <= 0.0) {
                    coutt(a4, x, y, c);
                    printf("你体力不足\n");
                    return 0;
                }
            } else {
                if (npcmove(a4npc, a4, x, y)) {
                    coutt(a4, x, y, c);
                    return 0;
                }
                if (way == 1) {
                    li = fmin(bli, li + 0.1);
                } else {
                    li = fmax(0.0, li - (way == 2 ? 0.5 : 1.0));
                }
                c = way;
                if (li <= 0.0) {
                    coutt(a4, x, y, c);
                    printf("你体力不足\n");
                    return 0;
                }
            }
            // 四扇钥匙门
            if (y == 13 && x == 24) {
                if (a4[25][13] != "O " && wd.find(" 体育办公室钥匙 ") != string::npos)
                    a4[25][13] = "O ";
            }
            if (y == 5 && x == 16) {
                if (a4[17][5] != "O " && wd.find(" 图书馆钥匙 ") != string::npos)
                    a4[17][5] = "O ";
            }
            if (y == 19 && x == 19) {
                if (a4[19][20] != "O " && wd.find(" 游泳馆钥匙 ") != string::npos)
                    a4[19][20] = "O ";
            }
            if (y == 27 && x == 26) {
                if (a4[26][26] != "O " && wd.find(" 游泳馆钥匙 ") != string::npos)
                    a4[26][26] = "O ";
            }
            coutt(a4, x, y, c);
            // 未开门的提示
            if (y == 13 && x == 24 && a4[25][13] != "O ") printf("需要体育办公室钥匙\n");
            if (y == 5 && x == 16 && a4[17][5] != "O ") printf("需要图书馆钥匙\n");
            if (y == 19 && x == 19 && a4[19][20] != "O ") printf("需要游泳馆钥匙\n");
            if (y == 27 && x == 26 && a4[26][26] != "O ") printf("需要游泳馆钥匙\n");
            an = 0;
        }
        if (GetAsyncKeyState(VK_ESCAPE) < 0) return 0;
        move(a4, &x, &y, &an, &c, &a);
        speed(&c);
        if (x == 22 && y == 26) {                    // 回楼梯间
            coutt(a4, 22, 26, c);
            a4[x][y] = "O ";
            return 3;
        }
        if (x == 25 && y == 13) {                    // 去图书馆
            coutt(a4, 25, 13, c);
            a4[x][y] = "O ";
            return 5;
        }
        if (x == 17 && y == 5) {                     // 去游泳馆
            coutt(a4, 17, 5, c);
            a4[x][y] = "O ";
            return 6;
        }
        if (x == 19 && y == 20) {                    // 通关（前门）
            coutt(a4, 19, 20, c);
            a4[x][y] = "O ";
            return 7;
        }
        if (x == 26 && y == 26) {                    // 通关（后门）
            coutt(a4, 26, 26, c);
            a4[x][y] = "O ";
            return 8;
        }
        Sleep(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 5：图书馆（14x13）
//   入口 o==4：从校园来 (2,11)
//   道具：(12,2) 图书馆钥匙；(12,11) 空空如也
//   出口：O(1,11) 回校园
// ---------------------------------------------------------------------------
int f5(int o) {
    Sleep(500);
    int x, y, an = 0, c;
    string a = "  ";
    if (o == 4) { x = 2; y = 11; a5[2][11] = "我"; }
    an = 0; c = way;
    coutt(a5, x, y, way);

    for (;;) {
        if (an) {
            if (c) {
                if (li <= 0.0) {
                    coutt(a5, x, y, c);
                    printf("你体力不足\n");
                    return 0;
                }
            } else {
                if (npcmove(a5npc, a5, x, y)) {
                    coutt(a5, x, y, c);
                    return 0;
                }
                if (way == 1) {
                    li = fmin(bli, li + 0.1);
                } else {
                    li = fmax(0.0, li - (way == 2 ? 0.5 : 1.0));
                }
                c = way;
                if (li <= 0.0) {
                    coutt(a5, x, y, c);
                    printf("你体力不足\n");
                    return 0;
                }
            }
            coutt(a5, x, y, c);
            an = 0;
            if (y == 2 && x == 12) {                 // 图书馆钥匙
                wd += "图书馆钥匙 ";
                a = "无";
                printf("获得图书馆钥匙\n");
            }
            if (y == 11 && x == 12) {                // 空书架
                a = "无";
                printf("这里空空如也\n");
            }
        }
        if (GetAsyncKeyState(VK_ESCAPE) < 0) return 0;
        move(a5, &x, &y, &an, &c, &a);
        speed(&c);
        if (x == 1 && y == 11) {                     // 回校园
            coutt(a5, 1, 11, c);
            a5[x][y] = "O ";
            return 4;
        }
        Sleep(30);
    }
}

// ---------------------------------------------------------------------------
// 关卡 6：游泳馆（30x16）
//   入口 o==4：从校园来 (2,13)
//   道具：(28,9) 游泳馆钥匙；(10,5) 饮料
//   出口：O(1,13) 回校园
// ---------------------------------------------------------------------------
int f6(int o) {
    Sleep(500);
    int x, y, an = 0, c;
    string a = "  ";
    if (o == 4) { x = 2; y = 13; a6[2][13] = "我"; }
    an = 0; c = way;
    coutt(a6, x, y, way);

    for (;;) {
        if (an) {
            if (c) {
                if (li <= 0.0) {
                    coutt(a6, x, y, c);
                    printf("你体力不足\n");
                    return 0;
                }
            } else {
                if (npcmove(a6npc, a6, x, y)) {
                    coutt(a6, x, y, c);
                    return 0;
                }
                if (way == 1) {
                    li = fmin(bli, li + 0.1);
                } else {
                    li = fmax(0.0, li - (way == 2 ? 0.5 : 1.0));
                }
                c = way;
                if (li <= 0.0) {
                    coutt(a6, x, y, c);
                    printf("你体力不足\n");
                    return 0;
                }
            }
            coutt(a6, x, y, c);
            an = 0;
            if (y == 9 && x == 28) {                 // 游泳馆钥匙
                wd += "游泳馆钥匙 ";
                a = "无";
                printf("获得游泳馆钥匙\n");
            }
            if (y == 5 && x == 10) {                 // 饮料
                a = "无";
                printf("获得1瓶饮料,体力上限+1\n");
                bli = bli + 1.0; li = li + 1.0;
            }
        }
        if (GetAsyncKeyState(VK_ESCAPE) < 0) return 0;
        move(a6, &x, &y, &an, &c, &a);
        speed(&c);
        if (x == 1 && y == 13) {                     // 回校园
            coutt(a6, 1, 13, c);
            a6[x][y] = "O ";
            return 4;
        }
        Sleep(30);
    }
}

// ---------------------------------------------------------------------------
// 主程序
// ---------------------------------------------------------------------------
int main() {
    setvbuf(stdout, nullptr, _IONBF, 0);   // 无缓冲输出：保证提示/画面即时显示
    system("mode con cols=100 lines=40");
    SetConsoleOutputCP(CP_UTF8);      // 中文 UTF-8 输出
    SetConsoleCP(CP_UTF8);
    SetConsoleTitleW(L"逃离9.4(测试1)");   // 宽字符标题，避免 UTF-8→ANSI 乱码
    hide();

    // 开场动画：逐字显示全部说明文字（数字白色，其余黄色）
    // 与原版 exe 数据段 aZengkeman 完全一致
    string startt =
        "(作者:zengkeman)\n"
        "彩蛋：\n"
        "1.开始前输入pl\n"
        "更新内容：\n"
        "1.修复存档\n"
        "游戏规则：\n"
        "1.无\n"
        "操作方式：\n"
        "1.使用WSAD键移动\n"
        "2.按数字键123可以切换回合移动步数\n"
        "3.按Q存档\n"
        "4.按Esc退出游戏\n"
        "(此游戏纯属娱乐)\n"
        "按回车开始游戏";
    string start = startt;
    color(2);
    for (size_t i = 0; i < start.size(); i++) {
        if (start[i] == '\n' && i + 1 < start.size()) {
            // 换行后的数字用白色
            char nx = start[i + 1];
            if (nx > 48 && nx <= 57) color(15);
            else color(14);
        }
        putchar(start[i]);
        Sleep(10);
    }
    color(7);
    std::getline(std::cin, start);
    printf("\x1B[2J\x1B[H");

    // 彩蛋入口
    int zkm = 0;   // 开发者模式
    int pl = 0;    // 彩蛋选项：1=无限体力 2=万能钥匙 3=全都要
    if (start == "@zkm") {
        printf("开发者模式开启\n");
        Sleep(1000);
        zkm = 1;
    }
    if (start == "pl") {
        printf("恭喜你发现了彩蛋!\n1.无限体力\n2.拥有万能钥匙\n3.全都要\n请选则：");
        for (;;) {
            Sleep(10);
            if (GetAsyncKeyState('1') < 0) break;
            if (GetAsyncKeyState('2') < 0) {
                printf("2\n获得万能钥匙");
                pl = 2;
                goto egg_done;
            }
            if (GetAsyncKeyState('3') < 0) {
                printf("3\n你太贪心了,一个都别想要");
                pl = 3;
                goto egg_done;
            }
        }
        printf("1\n获得无限体力");
        pl = 1;
    egg_done:
        Sleep(1000);
        goto main_menu;
    }

main_menu:
    ready();
    hide();
    way = 1;
    system("cls");
    {
        const char *dname = (lv == 1) ? "简单" : (lv == 2 ? "正常" : "困难");
        printf("1.开始游戏\n\n2.修改难度(当前：%s)\n\n3.退出游戏", dname);
    }
    for (;;) {
        Sleep(10);
        if (GetAsyncKeyState('1') < 0) {           // 开始游戏
            // 应用彩蛋/开发者效果
            if (zkm == 1) {
                wd += "体育办公室钥匙 宿舍门禁卡 图书馆钥匙 游泳馆钥匙 ";
                bli = 1001.0;
            }
            if (pl == 1) {
                bli = 1001.0;
            } else if (pl == 2) {
                wd += "体育办公室钥匙 宿舍门禁卡 图书馆钥匙 游泳馆钥匙 ";
            }

            // 有存档时询问是否回档
            if (!CD.empty()) {
                system("cls");
                printf("是否回档(y/n)\n");
                for (;;) {
                    Sleep(10);
                    if (GetAsyncKeyState('Y') < 0) break;
                    if (GetAsyncKeyState('N') < 0) goto no_load;
                }
                printf("\x1B[2J\x1B[H");
                for (size_t i = 0; i < CD.size(); i++)
                    printf("%d.%s\n", (int)i + 1, CD[i].name.c_str());
                printf("请选择存档：");
                string num;
                while (GetAsyncKeyState(VK_RETURN) >= 0) {
                    for (int j = '0'; j <= '9'; j++) {
                        if (GetAsyncKeyState(j) < 0 && (j != '0' || !num.empty())) {
                            printf("%c", j); num += (char)j; Sleep(150);
                        }
                    }
                    if (GetAsyncKeyState(VK_BACK) < 0 && !num.empty()) {
                        printf("\x1B[2J\x1B[H");
                        num.erase(num.size() - 1);
                        for (size_t i = 0; i < CD.size(); i++)
                            printf("%d.%s\n", (int)i + 1, CD[i].name.c_str());
                        printf("请选择存档：%s", num.c_str());
                        Sleep(150);
                    }
                }
                int idx = atoi(num.c_str()) - 1;
                if (idx >= 0 && idx < (int)CD.size()) {
                    S &cd = CD[idx];
                    CD_o = true;
                    map1 = cd.map1;
                    map2 = cd.map2;
                    CD_x = cd.x; CD_y = cd.y;
                    CD_a = cd.a;
                    lv = cd.lv;
                    ready();
                    // 恢复全部地图
                    for (int i = 0; i < 8;  i++) for (int j = 0; j < 8;  j++) a1[i][j] = cd.a1[i][j];
                    for (int i = 0; i < 19; i++) for (int j = 0; j < 13; j++) a2[i][j] = cd.a2[i][j];
                    for (int i = 0; i < 6;  i++) for (int j = 0; j < 8;  j++) a3[i][j] = cd.a3[i][j];
                    for (int i = 0; i < 31; i++) for (int j = 0; j < 31; j++) a4[i][j] = cd.a4[i][j];
                    for (int i = 0; i < 14; i++) for (int j = 0; j < 13; j++) a5[i][j] = cd.a5[i][j];
                    for (int i = 0; i < 30; i++) for (int j = 0; j < 16; j++) a6[i][j] = cd.a6[i][j];
                    wd = cd.wd;
                    a2npc = cd.a2npc; a4npc = cd.a4npc; a5npc = cd.a5npc; a6npc = cd.a6npc;
                    li = cd.li; bli = cd.bli;
                    start_end = cd.start_end;
                    printf("\n读档成功");
                } else {
                    printf("\n读档失败");
                }
                Sleep(800);
            }
        no_load:

            // 把 NPC 摆到地图上（a4 只在空格上放）
            for (size_t i = 0; i < a2npc.size(); i++) a2[a2npc[i].x][a2npc[i].y] = a2npc[i].s;
            for (size_t i = 0; i < a4npc.size(); i++)
                if (a4[a4npc[i].x][a4npc[i].y] == "  ")
                    a4[a4npc[i].x][a4npc[i].y] = a4npc[i].s;
            for (size_t i = 0; i < a5npc.size(); i++) a5[a5npc[i].x][a5npc[i].y] = a5npc[i].s;
            for (size_t i = 0; i < a6npc.size(); i++) a6[a6npc[i].x][a6npc[i].y] = a6npc[i].s;

            // 关卡主循环
            int v18 = map2, v19 = map1;
            while (1) {
                map3 = v18;
                map2 = v19;
                switch (v19) {
                    case 1: v19 = f1(v18); goto stage_done;
                    case 2: v19 = f2(v18); goto stage_done;
                    case 3: v19 = f3(v18); goto stage_done;
                    case 4: v19 = f4(v18); goto stage_done;
                }
                if (v19 == 5) break;                 // 去图书馆
                if (v19 == 6) {
                    v19 = f6(v18);
                stage_done:
                    map1 = v19;
                    v18 = map2;
                } else {
                    if (v19 == 7 || v19 == 8) {      // 通关
                        color(10);
                        printf("%s难度游戏成功\n", (lv == 1) ? "简单" : (lv == 2 ? "正常" : "困难"));
                        goto game_over;
                    }
                    if (v19 == 0) {                  // 失败
                        printf("游戏结束\n");
                        goto game_over;
                    }
                    v18 = v19;
                }
            }
            v19 = f5(v18);
            goto stage_done;

        game_over:
            // 是否生成"你的游戏过程.cpp"
            printf("是否生成你的游戏过程(y/n)");
            for (;;) {
                Sleep(10);
                if (GetAsyncKeyState('Y') < 0) {
                    // 用宽字符路径打开，避免 fopen 按系统 ANSI 代码页解释 UTF-8 文件名导致乱码
                    FILE *f = _wfopen(L"你的游戏过程.cpp", L"w");
                    start_end.push_back("\tSleep(5000);\n    return 0;\n");
                    start_end.push_back("}");
                    for (size_t i = 0; i < start_end.size(); i++)
                        fprintf(f, "%s", start_end[i].c_str());   // 内容保持 UTF-8
                    fclose(f);
                    start_end.clear();
                    break;
                }
                if (GetAsyncKeyState('N') < 0) {
                    start_end.clear();
                    break;
                }
            }
            show();
            goto main_menu;                         // 重新初始化并回主菜单
        }

        if (GetAsyncKeyState('2') < 0) {            // 换难度
            printf("\x1B[2J\x1B[H");
            printf("1.简单\n\n2.正常\n\n3.困难\n\n");
            Sleep(150);
            for (;;) {
                Sleep(10);
                if (GetAsyncKeyState('1') < 0) { lv = 1; ready(); break; }
                if (GetAsyncKeyState('2') < 0) { lv = 2; ready(); break; }
                if (GetAsyncKeyState('3') < 0) { lv = 3; ready(); break; }
            }
            printf("\x1B[2J\x1B[H");
            const char *dn = (lv == 1) ? "简单" : (lv == 2 ? "正常" : "困难");
            printf("1.开始游戏\n\n2.修改难度(当前：%s)\n\n3.退出游戏", dn);
            Sleep(250);
            continue;
        }

        if (GetAsyncKeyState('3') < 0) break;       // 退出
    }
    return 0;
}
