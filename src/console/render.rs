use super::state::AppState;
use crate::scheduler::TaskStatus;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Margin, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation},
    Frame,
};

pub fn render(app: &mut AppState, frame: &mut Frame) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .margin(1)
        .constraints([
            Constraint::Length(3),
            Constraint::Min(10),
            Constraint::Length(2),
        ])
        .split(frame.area());

    render_header(app, frame, chunks[0]);
    
    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(30),
            Constraint::Percentage(70),
        ])
        .split(chunks[1]);
    
    render_task_list(app, frame, main_chunks[0]);
    render_logs(app, frame, main_chunks[1]);
    render_status(app, frame, chunks[2]);
}

fn render_header(app: &AppState, frame: &mut Frame, area: Rect) {
    let completed = app.tasks.values().filter(|t| t.status.is_success()).count();
    let running = app.tasks.values().filter(|t| matches!(t.status, TaskStatus::Running)).count();
    let failed = app.tasks.values().filter(|t| t.status.is_failed()).count();
    
    let bar_len = 20;
    let filled = (app.progress as usize * bar_len) / 100;
    let bar = format!("{}{}", "█".repeat(filled), "░".repeat(bar_len - filled));
    
    let activation_color = if app.system_info.is_activated {
        Color::Green
    } else {
        Color::Yellow
    };
    
    let ps_status = if app.powershell_status.is_alive {
        (Color::Green, "PS运行中")
    } else if app.powershell_status.is_available {
        (Color::Yellow, "PS可用")
    } else {
        (Color::Red, "PS不可用")
    };
    
    let activation_display = if !app.system_info.activation_type.is_empty() {
        format!("{} [{}]", app.system_info.activation_status, app.system_info.activation_type)
    } else {
        app.system_info.activation_status.clone()
    };
    
    let text = Line::from(vec![
        Span::styled(&app.system_info.product_name, Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw(" "),
        Span::styled(activation_display, Style::default().fg(activation_color).add_modifier(Modifier::BOLD)),
        Span::raw("  "),
        Span::styled(ps_status.1, Style::default().fg(ps_status.0)),
        Span::raw("  "),
        Span::styled(&bar, Style::default().fg(Color::Green)),
        Span::styled(format!(" {}% ", app.progress), Style::default().fg(Color::Yellow)),
        Span::styled(format!("成{} 运{} 败{}", completed, running, failed), 
            Style::default().fg(if failed > 0 { Color::Yellow } else { Color::Green })),
    ]);

    frame.render_widget(
        Paragraph::new(text).alignment(Alignment::Left),
        area,
    );
}

fn render_task_list(app: &AppState, frame: &mut Frame, area: Rect) {
    let lines: Vec<Line> = app.task_order
        .iter()
        .filter_map(|id| app.tasks.get(id))
        .map(|task| {
            let (icon, color) = match &task.status {
                TaskStatus::Pending => ("○", Color::DarkGray),
                TaskStatus::Running => ("●", Color::Cyan),
                TaskStatus::Success => ("✓", Color::Green),
                TaskStatus::Failed(_) => ("✖", Color::Red),
                TaskStatus::Skipped(_) => ("⊘", Color::Yellow),
                _ => ("·", Color::DarkGray),
            };
            
            let status = match &task.status {
                TaskStatus::Pending => "等待",
                TaskStatus::Running => "执行中",
                TaskStatus::Success => "完成",
                TaskStatus::Failed(_) => "失败",
                TaskStatus::Skipped(_reason) => "跳过",
                _ => "",
            };
            
            Line::from(vec![
                Span::styled(icon, Style::default().fg(color).add_modifier(Modifier::BOLD)),
                Span::raw(" "),
                Span::styled(&task.name, Style::default()),
                Span::styled(format!(" [{}]", status), Style::default().fg(color)),
            ])
        })
        .collect();

    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default().borders(Borders::LEFT | Borders::RIGHT).title("任务")
        ),
        area,
    );
}

fn render_logs(app: &mut AppState, frame: &mut Frame, area: Rect) {
    let logs: Vec<Line> = app.logs.iter().map(|log| {
        let color = if log.starts_with("[错误]") {
            Color::Red
        } else if log.starts_with("[成功]") {
            Color::Green
        } else if log.starts_with("[警告]") {
            Color::Yellow
        } else {
            Color::White
        };
        Line::styled(log.as_str(), Style::default().fg(color))
    }).collect();

    let visible = area.height.saturating_sub(2) as usize;
    let total = app.logs.len();
    
    let paragraph = Paragraph::new(logs).block(
        Block::default().borders(Borders::LEFT | Borders::RIGHT).title("日志")
    );
    
    if total > visible {
        let scroll = app.log_scroll_offset.saturating_sub(visible.saturating_sub(1)) as u16;
        frame.render_widget(paragraph.scroll((scroll, 0)), area);
    } else {
        frame.render_widget(paragraph, area);
    }

    if total > 0 {
        app.log_scroll_state = app.log_scroll_state.content_length(total).position(app.log_scroll_offset);
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight),
            area.inner(Margin { vertical: 1, horizontal: 0 }),
            &mut app.log_scroll_state,
        );
    }
}

fn render_status(app: &AppState, frame: &mut Frame, area: Rect) {
    let text = Line::from(vec![
        Span::styled(&app.status, Style::default().fg(Color::Yellow)),
        Span::styled("  |  Q退出  ↑↓滚动  F跟随", Style::default().fg(Color::DarkGray)),
    ]);

    frame.render_widget(
        Paragraph::new(text).alignment(Alignment::Left),
        area,
    );
}
