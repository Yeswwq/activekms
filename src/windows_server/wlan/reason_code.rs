use windows::Win32::NetworkManagement::WiFi::WlanReasonCodeToString;

use super::WlanError;

pub fn reason_code_to_string(reason_code: u32) -> String {
    let buffer = [0u16; 256];
    
    unsafe {
        let result = WlanReasonCodeToString(
            reason_code,
            &buffer,
            None,
        );
        
        if result == 0 {
            let null_pos = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
            String::from_utf16_lossy(&buffer[..null_pos])
        } else {
            format!("未知错误代码: {} (0x{:08X})", reason_code, reason_code)
        }
    }
}

#[allow(dead_code)]
pub fn get_wlan_error_message(error_code: u32, reason_code: Option<u32>) -> String {
    let base_message = match error_code {
        0 => "操作成功".to_string(),
        1 => "功能错误".to_string(),
        2 => "系统找不到指定的文件".to_string(),
        5 => "访问被拒绝".to_string(),
        6 => "句柄无效".to_string(),
        87 => "参数错误".to_string(),
        1168 => "找不到元素".to_string(),
        1170 => "设备不存在".to_string(),
        1206 => "网络连接配置文件已损坏".to_string(),
        1208 => "扩展错误".to_string(),
        1210 => "格式无效".to_string(),
        1211 => "配置文件无效".to_string(),
        1212 => "配置文件不存在".to_string(),
        1213 => "配置文件已存在".to_string(),
        1214 => "配置文件被阻止".to_string(),
        1215 => "配置文件受限制".to_string(),
        1216 => "配置文件不匹配".to_string(),
        1217 => "配置文件资源冲突".to_string(),
        1218 => "配置文件列表已满".to_string(),
        1219 => "配置文件名称无效".to_string(),
        1220 => "配置文件密码无效".to_string(),
        1221 => "配置文件加密无效".to_string(),
        1222 => "配置文件认证无效".to_string(),
        1223 => "配置文件SSID无效".to_string(),
        1224 => "配置文件BSS类型无效".to_string(),
        1225 => "配置文件模式无效".to_string(),
        1226 => "配置文件安全无效".to_string(),
        1227 => "配置文件连接模式无效".to_string(),
        1228 => "配置文件自动连接无效".to_string(),
        1229 => "配置文件自动切换无效".to_string(),
        1230 => "配置文件P2P无效".to_string(),
        1231 => "配置文件主机网络无效".to_string(),
        1232 => "配置文件范围无效".to_string(),
        1233 => "配置文件名称冲突".to_string(),
        1234 => "配置文件名称过长".to_string(),
        1235 => "配置文件名称包含无效字符".to_string(),
        1236 => "配置文件名称为空".to_string(),
        1237 => "配置文件名称以空格开头或结尾".to_string(),
        1238 => "配置文件名称包含特殊字符".to_string(),
        1239 => "配置文件名称包含控制字符".to_string(),
        1240 => "配置文件名称包含非ASCII字符".to_string(),
        1241 => "配置文件名称包含非打印字符".to_string(),
        1242 => "配置文件名称包含空格".to_string(),
        1243 => "配置文件名称包含连字符".to_string(),
        1244 => "配置文件名称包含下划线".to_string(),
        1245 => "配置文件名称包含点号".to_string(),
        1246 => "配置文件名称包含逗号".to_string(),
        1247 => "配置文件名称包含分号".to_string(),
        1248 => "配置文件名称包含冒号".to_string(),
        1249 => "配置文件名称包含斜杠".to_string(),
        1250 => "配置文件名称包含反斜杠".to_string(),
        1251 => "配置文件名称包含引号".to_string(),
        1252 => "配置文件名称包含单引号".to_string(),
        1253 => "配置文件名称包含括号".to_string(),
        1254 => "配置文件名称包含大括号".to_string(),
        1255 => "配置文件名称包含方括号".to_string(),
        1256 => "配置文件名称包含尖括号".to_string(),
        1257 => "配置文件名称包含管道符".to_string(),
        1258 => "配置文件名称包含问号".to_string(),
        1259 => "配置文件名称包含星号".to_string(),
        1260 => "配置文件名称包含加号".to_string(),
        1261 => "配置文件名称包含等号".to_string(),
        1262 => "配置文件名称包含百分号".to_string(),
        1263 => "配置文件名称包含井号".to_string(),
        1264 => "配置文件名称包含美元符号".to_string(),
        1265 => "配置文件名称包含艾特符号".to_string(),
        1266 => "配置文件名称包含感叹号".to_string(),
        1267 => "配置文件名称包含波浪号".to_string(),
        1268 => "配置文件名称包含反引号".to_string(),
        1269 => "配置文件名称包含脱字符".to_string(),
        1270 => "配置文件名称包含和号".to_string(),
        1271 => "配置文件名称包含竖线".to_string(),
        1272 => "配置文件名称包含分节号".to_string(),
        1273 => "配置文件名称包含版权符号".to_string(),
        1274 => "配置文件名称包含注册商标符号".to_string(),
        1275 => "配置文件名称包含商标符号".to_string(),
        1276 => "配置文件名称包含度数符号".to_string(),
        1277 => "配置文件名称包含正负号".to_string(),
        1278 => "配置文件名称包含乘号".to_string(),
        1279 => "配置文件名称包含除号".to_string(),
        1280 => "配置文件名称包含段落符号".to_string(),
        1281 => "配置文件名称包含项目符号".to_string(),
        1282 => "配置文件名称包含省略号".to_string(),
        1283 => "配置文件名称包含破折号".to_string(),
        1284 => "配置文件名称包含非断开空格".to_string(),
        1285 => "配置文件名称包含软连字符".to_string(),
        1286 => "配置文件名称包含零宽空格".to_string(),
        1287 => "配置文件名称包含零宽非连字符".to_string(),
        1288 => "配置文件名称包含零宽连字符".to_string(),
        1289 => "配置文件名称包含左至右标记".to_string(),
        1290 => "配置文件名称包含右至左标记".to_string(),
        1291 => "配置文件名称包含左至右嵌入".to_string(),
        1292 => "配置文件名称包含右至左嵌入".to_string(),
        1293 => "配置文件名称包含左至右覆盖".to_string(),
        1294 => "配置文件名称包含右至左覆盖".to_string(),
        1295 => "配置文件名称包含弹出方向格式".to_string(),
        1296 => "配置文件名称包含阿拉伯字母格式".to_string(),
        1297 => "配置文件名称包含零宽非连接符".to_string(),
        1298 => "配置文件名称包含零宽连接符".to_string(),
        1299 => "配置文件名称包含从左至右隔离".to_string(),
        1300 => "配置文件名称包含从右至左隔离".to_string(),
        1301 => "配置文件名称包含弹出方向隔离".to_string(),
        1302 => "配置文件名称包含变体选择符".to_string(),
        1303 => "配置文件名称包含组合半标记".to_string(),
        1304 => "配置文件名称包含组合全标记".to_string(),
        1305 => "配置文件名称包含组合左半标记".to_string(),
        1306 => "配置文件名称包含组合右半标记".to_string(),
        1307 => "配置文件名称包含行分隔符".to_string(),
        1308 => "配置文件名称包含段落分隔符".to_string(),
        1309 => "配置文件名称包含字节顺序标记".to_string(),
        1310 => "配置文件名称包含替换字符".to_string(),
        1311 => "配置文件名称包含对象替换字符".to_string(),
        1312 => "配置文件名称包含功能标记".to_string(),
        1313 => "配置文件名称包含私有区域字符".to_string(),
        1314 => "配置文件名称包含补充私有区域A字符".to_string(),
        1315 => "配置文件名称包含补充私有区域B字符".to_string(),
        1316 => "配置文件名称包含代理对字符".to_string(),
        1317 => "配置文件名称包含非字符".to_string(),
        1318 => "配置文件名称包含保留字符".to_string(),
        1319 => "配置文件名称包含未分配字符".to_string(),
        1320 => "配置文件名称包含私有使用字符".to_string(),
        1321 => "配置文件名称包含高代理字符".to_string(),
        1322 => "配置文件名称包含低代理字符".to_string(),
        1323 => "配置文件名称包含非短格式字符".to_string(),
        1324 => "配置文件名称包含非字符代码点".to_string(),
        1325 => "配置文件名称包含无效UTF-16代理".to_string(),
        1326 => "配置文件名称包含无效UTF-8序列".to_string(),
        1327 => "配置文件名称包含无效UTF-32代码点".to_string(),
        1328 => "配置文件名称包含无效Unicode标量值".to_string(),
        1329 => "配置文件名称包含无效Unicode字符".to_string(),
        1330 => "配置文件名称包含无效字符".to_string(),
        _ => format!("Windows错误代码: {}", error_code),
    };
    
    if let Some(rc) = reason_code {
        if rc != 0 {
            let reason_msg = reason_code_to_string(rc);
            format!("{} (原因: {})", base_message, reason_msg)
        } else {
            base_message
        }
    } else {
        base_message
    }
}
