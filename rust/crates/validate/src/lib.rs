//! `Plain Craft Launcher 2/Modules/Base/ModValidate.vb` 输入验证规则体系的纯 Rust 重写。
//!
//! 与 VB 原实现的对应关系：
//! - [`ValidateRule::validate`] 对应 `Validate.Validate(Str As String) As String`：
//!   - `None` 对应 VB 的 `Nothing`（中断检查并直接通过）；
//!   - `Some("")` 对应通过；
//!   - `Some(msg)` 对应错误原因。
//! - [`validate`] 对应 `ModValidate.Validate(Text, ValidateRules)`。
//! - 每个 `Validate*` 结构体对应 `ModValidate.vb` 中的同名类。
//!
//! 相比 rust-anything 桥接版本新增的规则（原依赖 .NET 正则、委托、文件系统或多态规则数组，
//! 故以独立纯 Rust crate 实现）：[`ValidateRegex`]、[`ValidateFunc`]、
//! [`ValidateFolderName`]、[`ValidateFileName`]、[`ValidateFolderPath`] 与 [`validate`]。
//!
//! 说明：原实现依赖 Windows 文件系统与 .NET 正则；本 crate 在保留全部规则逻辑与文案的同时，
//! 用 `fancy-regex`（支持 .NET 常见的前后顾语法）与 `std::fs` 替代，因此除平台相关行为外可跨平台编译。

mod dotnet;

use dotnet::*;
use fancy_regex::Regex;

// ---------------------------------------------------------------------------
// 文案常量（逐字对应 ModValidate.vb）
// ---------------------------------------------------------------------------

const MSG_EMPTY: &str = "输入内容不能为空！";
const MSG_HTTP_INVALID: &str = "输入的网址无效！";
const MSG_INTEGER_TOO_BIG: &str = "请输入一个大小合理的数字！";
const MSG_INTEGER_PARSE: &str = "请输入一个整数！";
const MSG_INTEGER_OVER: &str = "不可超过 ";
const MSG_INTEGER_UNDER: &str = "不可低于 ";
const MSG_LENGTH_EXACT: &str = "长度必须为 ";
const MSG_LENGTH_MAX: &str = "长度最长为 ";
const MSG_LENGTH_MIN: &str = "长度至少需 ";
const MSG_CHARS_SUFFIX: &str = " 个字符！";
const MSG_EXCEPT_DEFAULT: &str = "输入内容不能包含 %";
const MSG_EXCEPT_SAME_DEFAULT: &str = "输入内容不能为 %";
const MSG_SAME_DEFAULT: &str = "输入内容有误";
const MSG_REGEX_DEFAULT: &str = "正则检查失败！";
const MSG_BANG: &str = "！";

// ---------------------------------------------------------------------------
// 规则 trait 与调度器
// ---------------------------------------------------------------------------

/// 单条输入验证规则，对应 VB 的抽象基类 `Validate`。
pub trait ValidateRule {
    /// 验证输入字符串，返回与 VB `Validate.Validate` 相同的三态结果。
    fn validate(&self, str_val: Option<&str>) -> Option<String>;
}

/// 依次执行一组规则，对应 `ModValidate.Validate(Text, ValidateRules)`。
///
/// 若某条规则返回 `None`（VB `Nothing`），立即返回空字符串表示直接通过；
/// 若返回非空错误原因则立即返回；否则继续下一条。
pub fn validate(text: Option<&str>, rules: &[&dyn ValidateRule]) -> String {
    let mut result = String::new();
    for rule in rules {
        result = match rule.validate(text) {
            None => return String::new(),
            Some(msg) if !msg.is_empty() => return msg,
            Some(_) => String::new(),
        };
    }
    result
}

// ---------------------------------------------------------------------------
// 纯文本规则
// ---------------------------------------------------------------------------

/// `ValidateNullable`：为空则中断检查并返回 `None`。
#[derive(Default)]
pub struct ValidateNullable;
impl ValidateRule for ValidateNullable {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        if str_val.is_none_or(|s| s.is_empty()) {
            None
        } else {
            Some(String::new())
        }
    }
}

/// `ValidateNullOrEmpty`：不能为 `Nothing` 或空字符串。
#[derive(Default)]
pub struct ValidateNullOrEmpty;
impl ValidateRule for ValidateNullOrEmpty {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        if str_val.is_none_or(|s| s.is_empty()) {
            Some(MSG_EMPTY.into())
        } else {
            Some(String::new())
        }
    }
}

/// `ValidateNullOrWhiteSpace`：不能为 `Nothing`、空串或全空白。
#[derive(Default)]
pub struct ValidateNullOrWhiteSpace;
impl ValidateRule for ValidateNullOrWhiteSpace {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        if is_null_or_white_space(str_val) {
            Some(MSG_EMPTY.into())
        } else {
            Some(String::new())
        }
    }
}

/// `ValidateFunc`：用 Rust 闭包替代 VB 的 `Func(Of String, String)` 委托。
pub struct ValidateFunc<F>
where
    F: Fn(Option<&str>) -> Option<String>,
{
    func: F,
}
impl<F> ValidateFunc<F>
where
    F: Fn(Option<&str>) -> Option<String>,
{
    pub fn new(func: F) -> Self {
        Self { func }
    }
}
impl<F> ValidateRule for ValidateFunc<F>
where
    F: Fn(Option<&str>) -> Option<String>,
{
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        (self.func)(str_val)
    }
}

/// `ValidateRegex`：必须匹配 .NET 正则（由 `fancy-regex` 提供前后顾等语法）。
pub struct ValidateRegex {
    pub pattern: String,
    pub error_description: String,
}
impl ValidateRegex {
    pub fn new(pattern: impl Into<String>) -> Self {
        Self {
            pattern: pattern.into(),
            error_description: MSG_REGEX_DEFAULT.into(),
        }
    }
    pub fn with_error_description(mut self, description: impl Into<String>) -> Self {
        self.error_description = description.into();
        self
    }
}
impl ValidateRule for ValidateRegex {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let matched = str_val
            .and_then(|s| {
                Regex::new(&self.pattern)
                    .ok()
                    .and_then(|re| re.is_match(s).ok())
            })
            .unwrap_or(false);
        if matched {
            Some(String::new())
        } else {
            Some(self.error_description.clone())
        }
    }
}

/// `ValidateHttp`：必须为完整网址（`^(http[s]?)\://`，区分大小写）。
#[derive(Default)]
pub struct ValidateHttp;
impl ValidateRule for ValidateHttp {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let s = match str_val {
            Some(s) => s,
            None => return Some(MSG_HTTP_INVALID.into()),
        };
        // VB：If Str.EndsWithF("/") Then Str = Str.Substring(0, Str.Length - 1)
        let s = s.strip_suffix('/').unwrap_or(s);
        // .NET `^(http[s]?)\://` 等价于 ^https?://
        if s.starts_with("http://") || s.starts_with("https://") {
            Some(String::new())
        } else {
            Some(MSG_HTTP_INVALID.into())
        }
    }
}

/// `ValidateInteger`：必须为指定区间内的整数。
pub struct ValidateInteger {
    pub min: i64,
    pub max: i64,
}
impl ValidateInteger {
    pub fn new(min: i64, max: i64) -> Self {
        Self { min, max }
    }
}
impl ValidateRule for ValidateInteger {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let s = match str_val {
            Some(s) => s,
            None => panic!("ValidateInteger.Validate: NullReferenceException"),
        };
        if utf16_len(Some(s)) > 9 {
            return Some(MSG_INTEGER_TOO_BIG.into());
        }
        let Some(val) = int_try_parse(s) else {
            return Some(MSG_INTEGER_PARSE.into());
        };
        if val > self.max {
            return Some(format!("{}{}{}", MSG_INTEGER_OVER, self.max, MSG_BANG));
        }
        if val < self.min {
            return Some(format!("{}{}{}", MSG_INTEGER_UNDER, self.min, MSG_BANG));
        }
        Some(String::new())
    }
}

/// `ValidateLength`：长度限制。
pub struct ValidateLength {
    pub min: i64,
    pub max: i64,
}
impl ValidateLength {
    pub fn new(min: i64, max: i64) -> Self {
        Self { min, max }
    }
}
impl ValidateRule for ValidateLength {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let len = utf16_len(str_val) as i64;
        if len != self.max && self.max == self.min {
            return Some(format!(
                "{}{}{}",
                MSG_LENGTH_EXACT, self.max, MSG_CHARS_SUFFIX
            ));
        }
        if len > self.max {
            return Some(format!(
                "{}{}{}",
                MSG_LENGTH_MAX, self.max, MSG_CHARS_SUFFIX
            ));
        }
        if len < self.min {
            return Some(format!(
                "{}{}{}",
                MSG_LENGTH_MIN, self.min, MSG_CHARS_SUFFIX
            ));
        }
        Some(String::new())
    }
}

/// `ValidateExcept`：不能包含指定子串（忽略大小写），错误信息中的 `%` 替换为命中的子串。
pub struct ValidateExcept {
    pub excepts: Vec<String>,
    pub error_message: Option<String>,
}
impl ValidateExcept {
    pub fn new(excepts: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            excepts: excepts.into_iter().map(Into::into).collect(),
            error_message: Some(MSG_EXCEPT_DEFAULT.into()),
        }
    }
    pub fn with_error_message(mut self, message: Option<String>) -> Self {
        self.error_message = message;
        self
    }
}
impl ValidateRule for ValidateExcept {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let s = match str_val {
            Some(s) => s,
            None => panic!("ValidateExcept.Validate: NullReferenceException"),
        };
        for ch in &self.excepts {
            if ordinal_ignore_case_contains(s, ch) {
                let msg = self.error_message.clone().unwrap_or_default();
                return Some(msg.replace('%', ch));
            }
        }
        Some(String::new())
    }
}

/// `ValidateExceptSame`：不能与指定字符串相同。
pub struct ValidateExceptSame {
    pub excepts: Vec<String>,
    pub error_message: Option<String>,
    pub ignore_case: bool,
}
impl ValidateExceptSame {
    /// 对应 VB 的构造默认 `ErrorMessage = "输入内容不能为 %"`。
    pub fn with_default_message(
        excepts: impl IntoIterator<Item = impl Into<String>>,
        ignore_case: bool,
    ) -> Self {
        Self::new(excepts, Some(MSG_EXCEPT_SAME_DEFAULT.into()), ignore_case)
    }
    pub fn new(
        excepts: impl IntoIterator<Item = impl Into<String>>,
        error_message: Option<String>,
        ignore_case: bool,
    ) -> Self {
        Self {
            excepts: excepts.into_iter().map(Into::into).collect(),
            error_message,
            ignore_case,
        }
    }
}
impl ValidateRule for ValidateExceptSame {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let Some(s) = str_val else {
            let msg = self.error_message.clone().unwrap_or_default();
            return Some(msg.replace('%', "null"));
        };
        for ch in &self.excepts {
            let eq = if self.ignore_case {
                dotnet_lower(s) == dotnet_lower(ch)
            } else {
                s == ch
            };
            if eq {
                let msg = self.error_message.clone().unwrap_or_default();
                return Some(msg.replace('%', ch));
            }
        }
        Some(String::new())
    }
}

/// `ValidateSame`：必须为特定字符串（`String.Compare` 的近似）。
pub struct ValidateSame {
    pub required: Option<String>,
    pub error_message: Option<String>,
    pub ignore_case: bool,
}
impl ValidateSame {
    /// 对应 VB 的构造默认 `ErrorMessage = "输入内容有误"`。
    pub fn with_default_message(required: Option<String>, ignore_case: bool) -> Self {
        Self::new(required, Some(MSG_SAME_DEFAULT.into()), ignore_case)
    }
    pub fn new(required: Option<String>, error_message: Option<String>, ignore_case: bool) -> Self {
        Self {
            required,
            error_message,
            ignore_case,
        }
    }
}
impl ValidateRule for ValidateSame {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let eq = match (str_val, self.required.as_deref()) {
            (None, None) => true,
            (Some(a), Some(b)) => {
                if self.ignore_case {
                    dotnet_lower(a) == dotnet_lower(b)
                } else {
                    a == b
                }
            }
            _ => false,
        };
        if eq {
            Some(String::new())
        } else {
            self.error_message.clone()
        }
    }
}

// ---------------------------------------------------------------------------
// 文件系统规则（依赖 Windows 文件名规则与目录枚举）
// ---------------------------------------------------------------------------

/// `Str.RegexCheck(".{2,}~\d")` / `RegexSeek(".{2,}~\d")`：NTFS 8.3 短名格式。
fn ntfs_83_regex() -> Regex {
    Regex::new(r".{2,}~\d").expect("NTFS 8.3 正则常量有效")
}

fn invalid_chars_with_minecraft(use_minecraft_char_check: bool) -> Vec<String> {
    let mut chars: Vec<String> = INVALID_FILE_NAME_CHARS
        .iter()
        .map(|c| c.to_string())
        .collect();
    if use_minecraft_char_check {
        chars.push("!".into());
        chars.push(";".into());
    }
    chars
}

fn reserved_names() -> Vec<String> {
    RESERVED_NAMES.iter().map(|s| (*s).to_string()).collect()
}

/// `ValidateFolderName`：对文件夹名的粗略特化检测。
pub struct ValidateFolderName {
    pub use_minecraft_char_check: bool,
    pub ignore_list: Option<Vec<String>>,
    /// 对应构造时 `DirectoryUtils.EnumerateDirectories(Folder)` 的结果；读取失败视为空。
    pub path_ignore: Option<Vec<String>>,
}
impl ValidateFolderName {
    /// 对应 `New(Folder, UseMinecraftCharCheck, IgnoreList)`。
    pub fn new(
        folder: Option<&str>,
        use_minecraft_char_check: bool,
        ignore_list: Option<Vec<String>>,
    ) -> Self {
        // VB 构造里用 On Error Resume Next 忽略枚举失败
        let path_ignore = folder.and_then(|f| enumerate_directories(f).ok());
        Self {
            use_minecraft_char_check,
            ignore_list,
            path_ignore,
        }
    }
}
impl ValidateRule for ValidateFolderName {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let s = match str_val {
            Some(s) => s,
            None => return Some(MSG_EMPTY.into()),
        };
        let check = |rule: &dyn ValidateRule| rule.validate(Some(s)).unwrap_or_default();
        let non_empty = |msg: String| if msg.is_empty() { None } else { Some(msg) };

        if let Some(msg) = non_empty(check(&ValidateNullOrWhiteSpace)) {
            return Some(msg);
        }
        if s.starts_with(' ') {
            return Some("文件夹名不能以空格开头！".into());
        }
        if s.ends_with(' ') {
            return Some("文件夹名不能以空格结尾！".into());
        }
        if let Some(msg) = non_empty(check(&ValidateLength::new(1, 100))) {
            return Some(msg);
        }
        if s.ends_with('.') {
            return Some("文件夹名不能以小数点结尾！".into());
        }
        let except =
            ValidateExcept::new(invalid_chars_with_minecraft(self.use_minecraft_char_check))
                .with_error_message(Some("文件夹名不可包含 % 字符！".into()));
        if let Some(msg) = non_empty(check(&except)) {
            return Some(msg);
        }
        let reserved =
            ValidateExceptSame::new(reserved_names(), Some("文件夹名不可为 %！".into()), true);
        if let Some(msg) = non_empty(check(&reserved)) {
            return Some(msg);
        }
        if ntfs_83_regex().is_match(s).unwrap_or(false) {
            return Some("文件夹名不能包含这一特殊格式！".into());
        }

        // 检查文件夹重名（忽略 IgnoreList）
        let mut arr: Vec<String> = Vec::new();
        if let Some(paths) = &self.path_ignore {
            for folder_path in paths {
                let name = get_last_part(folder_path);
                let ignored = self
                    .ignore_list
                    .as_ref()
                    .is_some_and(|list| list.iter().any(|x| x.eq_ignore_ascii_case(name)));
                if !ignored {
                    arr.push(name.to_string());
                }
            }
        }
        let same = ValidateExceptSame::new(arr, Some("不可与现有文件夹重名！".into()), true);
        Some(check(&same))
    }
}

/// `ValidateFileName`：对文件名的粗略特化检测。
pub struct ValidateFileName {
    pub use_minecraft_char_check: bool,
    pub ignore_case: bool,
    /// 对应 VB 的 `ParentFolder` 属性（默认 `Nothing`）。
    pub parent_folder: Option<String>,
    pub require_parent_folder_exists: bool,
}
impl ValidateFileName {
    pub fn new(_name: Option<String>, use_minecraft_char_check: bool, ignore_case: bool) -> Self {
        Self {
            use_minecraft_char_check,
            ignore_case,
            parent_folder: None,
            require_parent_folder_exists: true,
        }
    }
    pub fn with_parent_folder(mut self, parent_folder: Option<String>) -> Self {
        self.parent_folder = parent_folder;
        self
    }
    pub fn with_require_parent_folder_exists(mut self, require: bool) -> Self {
        self.require_parent_folder_exists = require;
        self
    }
}
impl ValidateRule for ValidateFileName {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let s = match str_val {
            Some(s) => s,
            None => return Some(MSG_EMPTY.into()),
        };
        let check = |rule: &dyn ValidateRule| rule.validate(Some(s)).unwrap_or_default();
        let non_empty = |msg: String| if msg.is_empty() { None } else { Some(msg) };

        if let Some(msg) = non_empty(check(&ValidateNullOrWhiteSpace)) {
            return Some(msg);
        }
        if s.starts_with(' ') {
            return Some("文件名不能以空格开头！".into());
        }
        if s.ends_with(' ') {
            return Some("文件名不能以空格结尾！".into());
        }
        let combined = format!("{}{}", s, self.parent_folder.as_deref().unwrap_or(""));
        let length_check = ValidateLength::new(1, 253)
            .validate(Some(&combined))
            .unwrap_or_default();
        if let Some(msg) = non_empty(length_check) {
            return Some(msg);
        }
        if s.ends_with('.') {
            return Some("文件名不能以小数点结尾！".into());
        }
        let except =
            ValidateExcept::new(invalid_chars_with_minecraft(self.use_minecraft_char_check))
                .with_error_message(Some("文件名不可包含 % 字符！".into()));
        if let Some(msg) = non_empty(check(&except)) {
            return Some(msg);
        }
        let reserved =
            ValidateExceptSame::new(reserved_names(), Some("文件名不可为 %！".into()), true);
        if let Some(msg) = non_empty(check(&reserved)) {
            return Some(msg);
        }
        if ntfs_83_regex().is_match(s).unwrap_or(false) {
            return Some("文件名不能包含这一特殊格式！".into());
        }
        if let Some(parent) = &self.parent_folder {
            let path = std::path::Path::new(parent);
            if path.is_dir() {
                let names = enumerate_file_names(parent).unwrap_or_default();
                let same = ValidateExceptSame::new(
                    names,
                    Some("不可与现有文件重名！".into()),
                    self.ignore_case,
                );
                if let Some(msg) = non_empty(check(&same)) {
                    return Some(msg);
                }
            } else if self.require_parent_folder_exists {
                return Some(format!("父文件夹不存在：{}", parent));
            }
        }
        Some(String::new())
    }
}

/// `ValidateFolderPath`：要求输入一个可用的文件夹路径。
pub struct ValidateFolderPath {
    pub use_minecraft_char_check: bool,
}
impl ValidateFolderPath {
    pub fn new(use_minecraft_char_check: bool) -> Self {
        Self {
            use_minecraft_char_check,
        }
    }
}
impl ValidateRule for ValidateFolderPath {
    fn validate(&self, str_val: Option<&str>) -> Option<String> {
        let s = match str_val {
            Some(s) => s,
            None => return Some(MSG_EMPTY.into()),
        };
        // 去除尾部斜线，统一为 \
        let replaced = s.replace('/', "\\");
        let trimmed = remove_slash_suffix(&replaced);
        let s = if !trimmed.ends_with(':') {
            trimmed.to_string()
        } else {
            replaced
        };

        let non_empty = |msg: String| if msg.is_empty() { None } else { Some(msg) };
        if let Some(msg) = non_empty(
            ValidateNullOrWhiteSpace
                .validate(Some(&s))
                .unwrap_or_default(),
        ) {
            return Some(msg);
        }
        if let Some(msg) = non_empty(
            ValidateLength::new(1, 254)
                .validate(Some(&s))
                .unwrap_or_default(),
        ) {
            return Some(msg);
        }
        // 检查 NTFS 8.3 文件名（RegexSeek 返回首个匹配）
        if let Ok(Some(m)) = ntfs_83_regex().find(&s) {
            return Some(format!("文件夹名不能包含 {} 这一特殊格式！", m.as_str()));
        }

        // 检查开头
        let mac_prefix = "\\\\Mac\\";
        if !s.starts_with(mac_prefix) {
            let drives = logical_drives();
            let upper = dotnet_upper_str(&s);
            let mut valid = false;
            for drive in drives {
                let first = drive.chars().next().unwrap_or('C').to_ascii_uppercase();
                let drive_name = format!("{}:\\", first);
                if upper == drive_name {
                    return Some(String::new());
                }
                if upper.starts_with(&drive_name) {
                    valid = true;
                    break;
                }
            }
            if !valid {
                return Some("文件夹路径头存在错误！".into());
            }
        }

        // 对首层以外的路径检查
        let parts: Vec<&str> = s.split('\\').collect();
        let start = if s.starts_with(mac_prefix) { 2 } else { 1 };
        for &sub in parts.iter().skip(start) {
            let sub_length_check = ValidateNullOrWhiteSpace
                .validate(Some(sub))
                .unwrap_or_default();
            if !sub_length_check.is_empty() {
                return Some("文件夹路径存在错误！".into());
            }
            let except =
                ValidateExcept::new(invalid_chars_with_minecraft(self.use_minecraft_char_check))
                    .with_error_message(Some("路径中存在无效字符！".into()));
            if let Some(msg) = non_empty(except.validate(Some(sub)).unwrap_or_default()) {
                return Some(msg);
            }
            if sub.starts_with(' ') {
                return Some("文件夹名不能以空格开头！".into());
            }
            if sub.ends_with(' ') {
                return Some("文件夹名不能以空格结尾！".into());
            }
            if sub.ends_with('.') {
                return Some("文件夹名不能以小数点结尾！".into());
            }
            let reserved =
                ValidateExceptSame::new(reserved_names(), Some("文件夹名不可为 %！".into()), false);
            if let Some(msg) = non_empty(reserved.validate(Some(sub)).unwrap_or_default()) {
                return Some(msg);
            }
        }
        Some(String::new())
    }
}

/// `String.ToUpperInvariant` 的近似（FolderPath 里比较盘符用）。
fn dotnet_upper_str(s: &str) -> String {
    s.chars().map(dotnet_upper_char).collect()
}

// ---------------------------------------------------------------------------
// 单元测试
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn check(rule: &dyn ValidateRule, s: Option<&str>) -> Option<String> {
        rule.validate(s)
    }

    #[test]
    fn basic_text_rules() {
        assert_eq!(check(&ValidateNullable, None), None);
        assert_eq!(check(&ValidateNullable, Some("")), None);
        assert_eq!(check(&ValidateNullable, Some("a")), Some(String::new()));
        assert_eq!(check(&ValidateNullOrEmpty, Some(" ")), Some(String::new()));
        assert_eq!(check(&ValidateNullOrEmpty, None), Some(MSG_EMPTY.into()));
        assert_eq!(
            check(&ValidateNullOrWhiteSpace, Some(" \t ")),
            Some(MSG_EMPTY.into())
        );
        assert_eq!(
            check(&ValidateNullOrWhiteSpace, Some(" a ")),
            Some(String::new())
        );
    }

    #[test]
    fn integer_and_length() {
        let i = ValidateInteger::new(0, 100);
        assert_eq!(check(&i, Some("+5")), Some(String::new()));
        assert_eq!(check(&i, Some(" 5 ")), Some(String::new()));
        assert_eq!(check(&i, Some("00012")), Some(String::new()));
        assert_eq!(check(&i, Some("123")), Some("不可超过 100！".into()));
        assert_eq!(check(&i, Some("-5")), Some("不可低于 0！".into()));
        assert_eq!(check(&i, Some("1.5")), Some(MSG_INTEGER_PARSE.into()));
        assert_eq!(check(&i, Some("１２３")), Some(MSG_INTEGER_PARSE.into()));
        assert_eq!(
            check(&i, Some("1234567890")),
            Some(MSG_INTEGER_TOO_BIG.into())
        );
        let l = ValidateLength::new(2, 4);
        assert_eq!(check(&l, Some("😀")), Some(String::new())); // 2 个 UTF-16 码元
        assert_eq!(check(&l, Some("a")), Some("长度至少需 2 个字符！".into()));
        assert_eq!(
            check(&ValidateLength::new(3, 3), Some("ab")),
            Some("长度必须为 3 个字符！".into())
        );
    }

    #[test]
    fn except_and_same() {
        let e = ValidateExcept::new(["!", ";"]);
        assert_eq!(check(&e, Some("a;b")), Some("输入内容不能包含 ;".into()));
        assert_eq!(check(&e, Some("abc")), Some(String::new()));
        let e2 = ValidateExcept::new(["ab"]).with_error_message(Some("禁止 % 哦".into()));
        assert_eq!(check(&e2, Some("xABy")), Some("禁止 ab 哦".into()));
        let s = ValidateExceptSame::new(["CON", "PRN"], Some("不能为 %".into()), true);
        assert_eq!(check(&s, Some("con")), Some("不能为 CON".into()));
        assert_eq!(check(&s, None), Some("不能为 null".into()));
        assert_eq!(
            check(
                &ValidateSame::new(Some("abc".into()), Some("有误".into()), true),
                Some("ABC")
            ),
            Some(String::new())
        );
    }

    #[test]
    fn regex_func_http() {
        let r = ValidateRegex::new(r"^(http[s]?)\://");
        assert_eq!(check(&r, Some("https://a.com")), Some(String::new()));
        assert_eq!(
            check(&r, Some("ftp://a.com")),
            Some(MSG_REGEX_DEFAULT.into())
        );
        let r2 = ValidateRegex::new(r"(?<=foo)\d+"); // lookbehind
        assert_eq!(check(&r2, Some("foo123")), Some(String::new()));
        assert_eq!(check(&r2, Some("bar123")), Some(MSG_REGEX_DEFAULT.into()));
        let f = ValidateFunc::new(|s| {
            if s == Some("ok") {
                Some(String::new())
            } else {
                Some("自定义错误".into())
            }
        });
        assert_eq!(check(&f, Some("ok")), Some(String::new()));
        assert_eq!(check(&f, Some("no")), Some("自定义错误".into()));
        assert_eq!(
            check(&ValidateHttp, Some("https://a.com/")),
            Some(String::new())
        );
        assert_eq!(
            check(&ValidateHttp, Some("HTTPS://a.com")),
            Some(MSG_HTTP_INVALID.into())
        );
        assert_eq!(check(&ValidateHttp, None), Some(MSG_HTTP_INVALID.into()));
    }

    #[test]
    fn dispatcher() {
        let nullable = ValidateNullable;
        let len = ValidateLength::new(2, 10);
        let empty = ValidateNullOrEmpty;
        let rules: &[&dyn ValidateRule] = &[&nullable, &len, &empty];
        assert_eq!(validate(None, rules), "");
        assert_eq!(validate(Some(""), rules), "");
        assert_eq!(validate(Some("a"), rules), "长度至少需 2 个字符！");
        assert_eq!(validate(Some("ok"), rules), "");
        let rules2: &[&dyn ValidateRule] = &[&empty, &len];
        assert_eq!(validate(Some(""), rules2), MSG_EMPTY);
    }

    #[test]
    fn folder_and_file_name_rules() {
        let folder = ValidateFolderName::new(None, true, None);
        assert_eq!(
            check(&folder, Some(" abc")),
            Some("文件夹名不能以空格开头！".into())
        );
        assert_eq!(
            check(&folder, Some("abc ")),
            Some("文件夹名不能以空格结尾！".into())
        );
        assert_eq!(
            check(&folder, Some("abc.")),
            Some("文件夹名不能以小数点结尾！".into())
        );
        assert_eq!(
            check(&folder, Some("a!b")),
            Some("文件夹名不可包含 ! 字符！".into())
        );
        assert_eq!(
            check(&folder, Some("con")),
            Some("文件夹名不可为 CON！".into())
        );
        assert_eq!(
            check(&folder, Some("ab~1")),
            Some("文件夹名不能包含这一特殊格式！".into())
        );
        assert_eq!(check(&folder, Some("a~1")), Some(String::new()));
        assert_eq!(check(&folder, Some("正常")), Some(String::new()));

        let file = ValidateFileName::new(None, true, true);
        assert_eq!(
            check(&file, Some(" abc")),
            Some("文件名不能以空格开头！".into())
        );
        assert_eq!(check(&file, Some("CON")), Some("文件名不可为 CON！".into()));
        assert_eq!(
            check(&file, Some("abc~1")),
            Some("文件名不能包含这一特殊格式！".into())
        );
        assert_eq!(check(&file, Some("正常")), Some(String::new()));
    }

    #[test]
    fn folder_path_rule() {
        let p = ValidateFolderPath::new(true);
        assert_eq!(check(&p, None), Some(MSG_EMPTY.into()));
        assert_eq!(check(&p, Some("")), Some(MSG_EMPTY.into()));
        assert_eq!(check(&p, Some("C:")), Some("文件夹路径头存在错误！".into()));
        assert_eq!(
            check(&p, Some("Z:\\a")),
            Some("文件夹路径头存在错误！".into())
        );
        assert_eq!(check(&p, Some("\\\\Mac\\a")), Some(String::new()));
        assert_eq!(check(&p, Some("C:\\a\\")), Some(String::new()));
        assert_eq!(check(&p, Some("C:/a/b")), Some(String::new()));
        assert_eq!(
            check(&p, Some("C:\\a\\ ")),
            Some("文件夹路径存在错误！".into())
        );
        assert_eq!(
            check(&p, Some("C:\\a\\CON")),
            Some("文件夹名不可为 CON！".into())
        );
        assert_eq!(
            check(&p, Some("C:\\a\\a!b")),
            Some("路径中存在无效字符！".into())
        );
        assert_eq!(
            check(&p, Some("C:\\a\\ab~1")),
            Some("文件夹名不能包含 C:\\a\\ab~1 这一特殊格式！".into())
        );
        assert_eq!(
            check(&p, Some("C:\\a\\b.")),
            Some("文件夹名不能以小数点结尾！".into())
        );
    }
}
